//! SDK 的共享协议、并发和传输生命周期验收。
use hub_sdk_rust::{Cancellation, HubClient, SdkError, hub_protocol::*};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{BufReader, DuplexStream, ReadHalf, WriteHalf},
    sync::mpsc,
};
const LIMIT: usize = 8192;
type Peer = (BufReader<ReadHalf<DuplexStream>>, WriteHalf<DuplexStream>);

// 断言失败/取消测试时也释放自己持有的回调，不留阻塞线程。
struct CallbackRelease(Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>);
impl Drop for CallbackRelease {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap() = true;
        self.0.1.notify_all();
    }
}

async fn receive(peer: &mut Peer) -> Message {
    tokio::time::timeout(Duration::from_secs(3), read_frame(&mut peer.0, LIMIT))
        .await
        .unwrap()
        .unwrap()
        .unwrap()
}
async fn send(peer: &mut Peer, message: Message) {
    tokio::time::timeout(
        Duration::from_secs(3),
        write_frame(&mut peer.1, &message, LIMIT),
    )
    .await
    .unwrap()
    .unwrap();
}
fn response(id: RequestId, result: Value) -> Message {
    Message::Response(Response {
        jsonrpc: "2.0".into(),
        id,
        result,
    })
}
fn request(message: Message) -> Request {
    if let Message::Request(request) = message {
        request
    } else {
        panic!("request expected")
    }
}
async fn pair() -> (HubClient, Peer) {
    pair_with_capacity(LIMIT).await
}
async fn pair_with_capacity(capacity: usize) -> (HubClient, Peer) {
    let (client_io, server_io) = tokio::io::duplex(capacity);
    let (reader, writer) = tokio::io::split(client_io);
    let (server_read, server_write) = tokio::io::split(server_io);
    let mut peer = (BufReader::new(server_read), server_write);
    let server = async {
        let hello = request(receive(&mut peer).await);
        assert_eq!(hello.method, "hub.hello");
        let params: HelloParams = serde_json::from_value(hello.params.unwrap()).unwrap();
        assert_eq!(params.token, "token");
        send(
            &mut peer,
            response(
                hello.id.unwrap(),
                json!({"session_id":"s","version":{"major":1,"minor":0}}),
            ),
        )
        .await;
    };
    let ((), client) = tokio::join!(
        server,
        HubClient::from_io(
            reader,
            writer,
            "token",
            "com.example.rust",
            ProtocolVersion::new(1, 0),
            LIMIT
        )
    );
    (client.unwrap(), peer)
}

#[tokio::test]
async fn backpressure_timeout_keeps_frames_whole_and_close_does_not_wait_for_peer() {
    let (client, mut peer) = pair_with_capacity(64).await;
    let result = client
        .call(
            "other.wait",
            json!("x".repeat(4096)),
            Duration::from_millis(20),
        )
        .await;
    assert!(matches!(result, Err(SdkError::Timeout)));
    // 超时期间写任务仍被 64 字节管道阻塞；之后读取必须得到完整请求和完整取消。
    let invoke = request(receive(&mut peer).await);
    assert_eq!(invoke.method, "hub.invoke");
    assert_eq!(
        invoke.params.unwrap()["input"].as_str().unwrap().len(),
        4096
    );
    assert_eq!(request(receive(&mut peer).await).method, "hub.cancel");
    let clone = client.clone();
    let pending = tokio::spawn(async move {
        clone
            .call(
                "other.wait",
                json!("y".repeat(4096)),
                Duration::from_secs(2),
            )
            .await
    });
    tokio::task::yield_now().await;
    tokio::time::timeout(Duration::from_millis(100), client.close())
        .await
        .unwrap();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(1), pending)
            .await
            .unwrap()
            .unwrap(),
        Err(SdkError::Disconnected)
    ));
    assert!(matches!(
        client.wait_connected(Duration::from_secs(1)).await,
        Err(SdkError::Disconnected)
    ));
}

#[tokio::test]
async fn remote_shutdown_closes_transport_and_rejects_new_requests() {
    let (client, mut peer) = pair().await;
    send(
        &mut peer,
        Message::Request(Request::notification("tool.shutdown", json!({}))),
    )
    .await;
    tokio::time::timeout(Duration::from_millis(200), client.disconnected())
        .await
        .unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(200), read_frame(&mut peer.0, LIMIT))
            .await
            .unwrap()
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        client
            .request("example", json!({}), Duration::from_secs(1))
            .await,
        Err(SdkError::Disconnected)
    ));
    client.close().await;
}

#[tokio::test]
async fn writer_failure_disconnects_without_waiting_for_read_eof() {
    let (client, _peer) = pair().await;
    // 本地帧校验失败使写任务退出；对端仍保持读写打开。
    assert!(
        client
            .notify("oversized", json!("x".repeat(LIMIT + 1)))
            .await
            .is_err()
    );
    tokio::time::timeout(Duration::from_millis(200), client.disconnected())
        .await
        .unwrap();
    assert!(!client.is_connected());
    client.close().await;
}

#[tokio::test]
async fn cancellation_while_write_is_blocked_returns_without_truncating_frame() {
    let (client, mut peer) = pair_with_capacity(64).await;
    let signal = Cancellation::default();
    let call = client.call_with_options(
        "other.wait",
        json!("x".repeat(4096)),
        Duration::from_secs(2),
        signal.clone(),
        None,
        None,
    );
    let cancel = async {
        tokio::time::sleep(Duration::from_millis(20)).await;
        signal.cancel();
    };
    let (result, ()) = tokio::time::timeout(Duration::from_millis(200), async {
        tokio::join!(call, cancel)
    })
    .await
    .unwrap();
    assert!(matches!(result, Err(SdkError::Cancelled)));
    assert_eq!(request(receive(&mut peer).await).method, "hub.invoke");
    assert_eq!(request(receive(&mut peer).await).method, "hub.cancel");
    client.close().await;
}

#[tokio::test]
async fn handshake_rejects_incompatible_versions_and_preserves_authentication_errors() {
    for deny in [false, true] {
        let (local, remote) = tokio::io::duplex(LIMIT);
        let (reader, writer) = tokio::io::split(local);
        let (read, write) = tokio::io::split(remote);
        let mut peer = (BufReader::new(read), write);
        let server = async {
            let hello = request(receive(&mut peer).await);
            let message = if deny {
                Message::Error(ErrorResponse {
                    jsonrpc: "2.0".into(),
                    id: hello.id,
                    error: RpcError::business(ErrorCode::PermissionDenied, "bad token")
                        .with_data(json!({"reason":"token"})),
                })
            } else {
                response(
                    hello.id.unwrap(),
                    json!({"session_id":"s","version":{"major":2,"minor":0}}),
                )
            };
            send(&mut peer, message).await;
        };
        let (result, ()) = tokio::join!(
            HubClient::from_io(
                reader,
                writer,
                "token",
                "tool",
                ProtocolVersion::new(1, 0),
                LIMIT
            ),
            server
        );
        if deny {
            assert!(matches!(
                result,
                Err(SdkError::Rpc {
                    code: -32003,
                    data: Some(_),
                    ..
                })
            ));
        } else {
            assert!(matches!(result, Err(SdkError::Protocol(_))));
        }
    }
}

#[tokio::test]
async fn provider_progress_log_error_and_cancellation_keep_reader_responsive() {
    let (client, mut peer) = pair().await;
    client.capability(
        CapabilityDescriptor {
            name: "echo".into(),
            description: "echo".into(),
            streaming: true,
        },
        |input, context| async move {
            context.progress(0.5, Some("working".into())).await.unwrap();
            context.log("info", "log").await.unwrap();
            if input == json!("wait") {
                context.cancellation.cancelled().await;
                context.check_cancelled()?;
            }
            if input == json!("deny") {
                return Err(RpcError::business(ErrorCode::PermissionDenied, "denied")
                    .with_data(json!({"scope":"test"})));
            }
            Ok(input)
        },
    );
    let registration = client.register_capabilities();
    let server = async {
        let registration = request(receive(&mut peer).await);
        assert_eq!(registration.method, "hub.register");
        send(&mut peer, response(registration.id.unwrap(), json!({}))).await;
    };
    let (result, ()) = tokio::join!(registration, server);
    result.unwrap();
    for (index, input) in [
        ("one", json!({"ok":true})),
        ("two", json!("deny")),
        ("three", json!("wait")),
    ] {
        send(
            &mut peer,
            Message::Request(Request::new(
                "tool.invoke",
                json!({"invocation_id":index,"capability":"com.example.rust.echo","input":input}),
                RequestId::String(index.into()),
            )),
        )
        .await;
        assert_eq!(request(receive(&mut peer).await).method, "$/progress");
        assert_eq!(request(receive(&mut peer).await).method, "$/log");
        if index == "three" {
            send(
                &mut peer,
                Message::Request(Request::notification(
                    "tool.cancel",
                    json!({"invocation_id":index}),
                )),
            )
            .await;
        }
        match receive(&mut peer).await {
            Message::Response(result) => {
                assert_eq!(index, "one");
                assert_eq!(result.result["output"], input);
            }
            Message::Error(error) => {
                assert_eq!(
                    error.error.code,
                    if index == "two" { -32003 } else { -32005 }
                );
                if index == "two" {
                    assert_eq!(error.error.data.unwrap()["scope"], "test");
                }
            }
            Message::Request(_) => panic!("response expected"),
        }
    }
    client.close().await;
}

#[tokio::test]
async fn concurrent_calls_match_ids_progress_events_and_errors() {
    let (client, mut peer) = pair().await;
    let (events, mut event_rx) = mpsc::unbounded_channel();
    let subscription = client.on_event("test.*", move |event| {
        let _ = events.send(event.data);
    });
    let server = async {
        let subscribe = request(receive(&mut peer).await);
        send(&mut peer, response(subscribe.id.unwrap(), json!({}))).await;
    };
    let (result, ()) = tokio::join!(subscription, server);
    result.unwrap();
    send(
        &mut peer,
        Message::Request(Request::notification(
            "$/event",
            json!({"topic":"test.done","publisher":"other","data":7}),
        )),
    )
    .await;
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(2), event_rx.recv())
            .await
            .unwrap(),
        Some(json!(7))
    );
    let (progress, mut progress_rx) = mpsc::unbounded_channel();
    let (logs, mut log_rx) = mpsc::unbounded_channel();
    let first = client.call_with_options(
        "other.echo",
        json!(1),
        Duration::from_secs(2),
        Cancellation::default(),
        Some(Arc::new(move |p| {
            let _ = progress.send(p.progress);
        })),
        Some(Arc::new(move |p| {
            let _ = logs.send(p.message);
        })),
    );
    let second = client.call("other.echo", json!(2), Duration::from_secs(2));
    let server = async {
        let first = request(receive(&mut peer).await);
        let second = request(receive(&mut peer).await);
        let id = match first.id.as_ref().unwrap() {
            RequestId::Number(id) => id.to_string(),
            RequestId::String(_) => panic!("number"),
        };
        send(
            &mut peer,
            Message::Request(Request::notification(
                "$/progress",
                json!({"invocation_id":id,"progress":0.5}),
            )),
        )
        .await;
        send(
            &mut peer,
            Message::Request(Request::notification(
                "$/log",
                json!({"invocation_id":id,"level":"info","message":"hello"}),
            )),
        )
        .await;
        send(&mut peer, response(second.id.unwrap(), json!({"output":2}))).await;
        send(
            &mut peer,
            Message::Error(ErrorResponse {
                jsonrpc: "2.0".into(),
                id: first.id,
                error: RpcError::business(ErrorCode::PermissionDenied, "denied")
                    .with_data(json!({"scope":"test"})),
            }),
        )
        .await;
    };
    let (a, b, ()) = tokio::join!(first, second, server);
    assert!(matches!(
        a,
        Err(SdkError::Rpc {
            code: -32003,
            data: Some(_),
            ..
        })
    ));
    assert_eq!(b.unwrap()["output"], 2);
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(2), progress_rx.recv())
            .await
            .unwrap(),
        Some(0.5)
    );
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(2), log_rx.recv())
            .await
            .unwrap(),
        Some("hello".into())
    );
    client.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn feedback_source_order_and_terminal_wait_while_another_call_stays_responsive() {
    let (client, mut peer) = pair().await;
    let gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let release = CallbackRelease(gate.clone());
    let entered = Arc::new(tokio::sync::Notify::new());
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let capture = seen.clone();
    let callback_gate = gate.clone();
    let callback_entered = entered.clone();
    let progress = Arc::new(move |value: ProgressParams| {
        if value.message.as_deref() == Some("started") {
            callback_entered.notify_one();
            let (lock, changed) = &*callback_gate;
            let (_opened, timeout) = changed
                .wait_timeout_while(lock.lock().unwrap(), Duration::from_secs(3), |open| !*open)
                .unwrap();
            assert!(!timeout.timed_out(), "测试必须有界释放首个回调");
        }
        capture.lock().unwrap().push(value.message.unwrap());
    });
    let capture = seen.clone();
    let caller = client.clone();
    let mut first = tokio::spawn(async move {
        caller
            .call_with_options(
                "other.ordered",
                json!({}),
                Duration::from_secs(3),
                Cancellation::default(),
                Some(progress),
                Some(Arc::new(move |log| {
                    capture.lock().unwrap().push(log.message);
                })),
            )
            .await
    });
    let invoke = request(receive(&mut peer).await);
    let RequestId::Number(id) = invoke.id.unwrap() else {
        panic!("number ID")
    };
    send(
        &mut peer,
        Message::Request(Request::notification(
            "$/progress",
            json!({"invocation_id":id.to_string(),"progress":0.25,"message":"started"}),
        )),
    )
    .await;
    tokio::time::timeout(Duration::from_secs(1), entered.notified())
        .await
        .unwrap();
    send(
        &mut peer,
        Message::Request(Request::notification(
            "$/log",
            json!({"invocation_id":id.to_string(),"level":"info","message":"log"}),
        )),
    )
    .await;
    send(
        &mut peer,
        Message::Request(Request::notification(
            "$/progress",
            json!({"invocation_id":id.to_string(),"progress":1.0,"message":"finished"}),
        )),
    )
    .await;
    send(
        &mut peer,
        response(RequestId::Number(id), json!({"output":true})),
    )
    .await;
    // 同连接另一调用完成是读循环已越过前面完整通知/结果的确定性屏障。
    let ping = client.request("hub.ping", json!({}), Duration::from_secs(1));
    let answer = async {
        let ping = request(receive(&mut peer).await);
        send(&mut peer, response(ping.id.unwrap(), json!({"ok":true}))).await;
    };
    let (ping, ()) = tokio::join!(ping, answer);
    assert_eq!(
        ping.unwrap()["ok"],
        true,
        "慢回调不能阻塞共享读循环/其他调用"
    );
    let premature = tokio::time::timeout(Duration::from_millis(100), &mut first).await;
    let while_blocked = seen.lock().unwrap().clone();
    drop(release);
    assert!(
        premature.is_err(),
        "terminal不能越过尚未完成的源通知；回调实际顺序={while_blocked:?}"
    );
    assert_eq!(first.await.unwrap().unwrap()["output"], true);
    assert_eq!(*seen.lock().unwrap(), ["started", "log", "finished"]);
    client.close().await;
}

#[tokio::test]
async fn timeout_cancellation_disconnect_and_dropped_future_release_pending() {
    let (client, mut peer) = pair().await;
    let timeout = client.call("other.wait", Value::Null, Duration::from_millis(20));
    let server = async {
        let invoke = request(receive(&mut peer).await);
        let cancel = request(receive(&mut peer).await);
        assert_eq!(cancel.method, "hub.cancel");
        assert_eq!(
            cancel.params.unwrap()["invocation_id"],
            match invoke.id.unwrap() {
                RequestId::Number(id) => id.to_string(),
                RequestId::String(_) => unreachable!(),
            }
        );
    };
    let (result, ()) = tokio::join!(timeout, server);
    assert!(matches!(result, Err(SdkError::Timeout)));
    let signal = Cancellation::default();
    let cancelled = client.call_with_options(
        "other.wait",
        Value::Null,
        Duration::from_secs(2),
        signal.clone(),
        None,
        None,
    );
    let server = async {
        let _ = receive(&mut peer).await;
        signal.cancel();
        assert_eq!(request(receive(&mut peer).await).method, "hub.cancel");
    };
    let (result, ()) = tokio::join!(cancelled, server);
    assert!(matches!(result, Err(SdkError::Cancelled)));
    let clone = client.clone();
    let dropped = tokio::spawn(async move {
        clone
            .call("other.wait", Value::Null, Duration::from_secs(2))
            .await
    });
    let _ = receive(&mut peer).await;
    dropped.abort();
    assert_eq!(request(receive(&mut peer).await).method, "hub.cancel");
    let call = client.call("other.wait", Value::Null, Duration::from_secs(2));
    let disconnect = async {
        let _ = receive(&mut peer).await;
        drop(peer);
    };
    let (result, ()) = tokio::join!(call, disconnect);
    assert!(matches!(result, Err(SdkError::Disconnected)));
    client.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn blocked_feedback_timeout_cancel_and_overflow_cancel_only_their_invocation() {
    for mode in ["timeout", "cancel", "overflow"] {
        let (client, mut peer) = pair().await;
        let gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let release = CallbackRelease(gate.clone());
        let entered = Arc::new(tokio::sync::Notify::new());
        let callback_entered = entered.clone();
        let cancellation = Cancellation::default();
        let signal = cancellation.clone();
        let caller = client.clone();
        let task = tokio::spawn(async move {
            caller
                .call_with_options(
                    "other.blocked",
                    json!({}),
                    Duration::from_millis(if mode == "timeout" { 250 } else { 2000 }),
                    signal,
                    Some(Arc::new(move |_| {
                        callback_entered.notify_one();
                        let (lock, changed) = &*gate;
                        let (_open, deadline) = changed
                            .wait_timeout_while(
                                lock.lock().unwrap(),
                                Duration::from_secs(3),
                                |open| !*open,
                            )
                            .unwrap();
                        assert!(!deadline.timed_out());
                    })),
                    Some(Arc::new(|_| {})),
                )
                .await
        });
        let invoke = request(receive(&mut peer).await);
        let RequestId::Number(id) = invoke.id.unwrap() else {
            panic!("number ID")
        };
        send(
            &mut peer,
            Message::Request(Request::notification(
                "$/progress",
                json!({"invocation_id":id.to_string(),"progress":0.25,"message":"started"}),
            )),
        )
        .await;
        tokio::time::timeout(Duration::from_secs(1), entered.notified())
            .await
            .unwrap();
        for _ in 0..if mode == "overflow" { 32 } else { 1 } {
            send(
                &mut peer,
                Message::Request(Request::notification(
                    "$/log",
                    json!({"invocation_id":id.to_string(),"level":"info","message":"queued"}),
                )),
            )
            .await;
        }
        if mode == "cancel" {
            cancellation.cancel();
        }
        let result = tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .unwrap()
            .unwrap();
        let cancel = request(receive(&mut peer).await);
        assert_eq!(cancel.method, "hub.cancel");
        assert_eq!(cancel.params.unwrap()["invocation_id"], id.to_string());
        // 相同连接保持可用；没有全局callback锁，也不关闭健康的其它调用。
        let ping = client.request("hub.ping", json!({}), Duration::from_secs(1));
        let answer = async {
            let ping = request(receive(&mut peer).await);
            send(&mut peer, response(ping.id.unwrap(), json!({"ok":true}))).await;
        };
        let (healthy, ()) = tokio::join!(ping, answer);
        drop(release);
        assert_eq!(healthy.unwrap()["ok"], true);
        match mode {
            "timeout" => assert!(matches!(result, Err(SdkError::Timeout))),
            "cancel" => assert!(matches!(result, Err(SdkError::Cancelled))),
            _ => assert!(
                matches!(result, Err(SdkError::Protocol(message)) if message.contains("feedback budget exceeded"))
            ),
        }
        client.close().await;
    }
}

#[tokio::test]
async fn endpoint_restart_refreshes_token_and_restores_provider_and_event_subscriptions() {
    use tokio::net::TcpListener;
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join(format!("06-sdk-endpoint-{}.json", std::process::id()));
    let first = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let second = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let second_port = second.local_addr().unwrap().port();
    let file = |port, token| json!({"host":"127.0.0.1","port":port,"token":token,"version":{"major":1,"minor":0}});
    std::fs::write(
        &path,
        file(first.local_addr().unwrap().port(), "old").to_string(),
    )
    .unwrap();
    let server_path = path.clone();
    let server = tokio::spawn(async move {
        for (index, listener) in [first, second].into_iter().enumerate() {
            let (stream, _) = tokio::time::timeout(Duration::from_secs(3), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let (reader, writer) = stream.into_split();
            let mut reader = BufReader::new(reader);
            let mut writer = writer;
            let Message::Request(hello) = read_frame(&mut reader, LIMIT).await.unwrap().unwrap()
            else {
                panic!("hello")
            };
            assert_eq!(
                hello.params.unwrap()["token"],
                if index == 0 { "old" } else { "new" }
            );
            write_frame(
                &mut writer,
                &response(
                    hello.id.unwrap(),
                    json!({"session_id":format!("s{index}"),"version":{"major":1,"minor":0}}),
                ),
                LIMIT,
            )
            .await
            .unwrap();
            for expected in ["hub.register", "hub.event.subscribe"] {
                let Message::Request(req) = read_frame(&mut reader, LIMIT).await.unwrap().unwrap()
                else {
                    panic!("request")
                };
                assert_eq!(req.method, expected);
                if expected == "hub.register" {
                    assert_eq!(req.params.as_ref().unwrap()["provides"][0]["name"], "echo");
                }
                if index == 1 && expected == "hub.event.subscribe" {
                    // 注册恢复期间收到的能力调用不能丢弃。
                    write_frame(&mut writer, &Message::Request(Request::new("tool.invoke", json!({"capability":"com.example.rust.echo","invocation_id":"after-restart","input":8}), RequestId::Number(900))), LIMIT).await.unwrap();
                }
                write_frame(&mut writer, &response(req.id.unwrap(), json!({})), LIMIT)
                    .await
                    .unwrap();
            }
            if index == 0 {
                std::fs::write(&server_path, json!({"host":"127.0.0.1","port":second_port,"token":"new","version":{"major":1,"minor":0}}).to_string()).unwrap();
            } else {
                let Message::Response(reply) =
                    read_frame(&mut reader, LIMIT).await.unwrap().unwrap()
                else {
                    panic!("result")
                };
                assert_eq!(reply.result["output"], 8);
            }
        }
    });
    let client = HubClient::connect_from_endpoint_file(&path, "com.example.rust")
        .await
        .unwrap();
    client.capability(
        CapabilityDescriptor {
            name: "echo".into(),
            description: String::new(),
            streaming: false,
        },
        |input, _context| async move { Ok(input) },
    );
    client.register_capabilities().await.unwrap();
    client.subscribe_event("test.*").await.unwrap();
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(client.session_id(), "s1");
    client.close().await;
}
