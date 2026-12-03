use serde_json::{json, Value};
use std::{env, io::{BufRead, BufReader, Write}, net::TcpStream};

fn send(stream: &mut TcpStream, message: Value) -> Result<(), Box<dyn std::error::Error>> {
    writeln!(stream, "{}", serde_json::to_string(&message)?)?;
    stream.flush()?;
    Ok(())
}
fn receive(reader: &mut BufReader<TcpStream>) -> Result<Value, Box<dyn std::error::Error>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 { return Err("hubd closed the connection".into()); }
    Ok(serde_json::from_str(&line)?)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tool_id = "__TOOL_ID__";
    let oneshot = __ONESHOT__;
    let endpoint = env::var("HUB_ENDPOINT")?;
    let (host, port) = endpoint.rsplit_once(':').ok_or("invalid HUB_ENDPOINT")?;
    let mut stream = TcpStream::connect((host, port.parse::<u16>()?))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    send(&mut stream, json!({"jsonrpc":"2.0","id":1,"method":"hub.hello","params":{"token":env::var("HUB_TOKEN")?,"tool_id":tool_id,"version":{"major":1,"minor":0}}}))?;
    let hello = receive(&mut reader)?;
    if !hello.get("error").unwrap_or(&Value::Null).is_null() { return Err("hub.hello failed".into()); }
    send(&mut stream, json!({"jsonrpc":"2.0","id":2,"method":"hub.register","params":{"provides":[{"name":"ping","description":"Example capability","streaming":false}]}}))?;
    let registration = receive(&mut reader)?;
    if !registration.get("error").unwrap_or(&Value::Null).is_null() { return Err("hub.register failed".into()); }
    loop {
        let request = receive(&mut reader)?;
        if request["method"] == "tool.invoke" {
            send(&mut stream, json!({"jsonrpc":"2.0","id":request["id"],"result":{"output":{"pong":true,"input":request["params"]["input"]}}}))?;
            if oneshot { break; }
        }
    }
    Ok(())
}
