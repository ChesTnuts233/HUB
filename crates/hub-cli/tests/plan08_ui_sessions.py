"""Plan08：独立管理发行/真实hubd/独立UI socket回归。只在本轮target home运行，不是WebView或OS验收。"""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import time
import uuid

ROOT = Path(__file__).resolve().parents[3]
TARGET = ROOT / 'target'
BIN = (Path(os.environ['CARGO_TARGET_DIR']) / 'debug').resolve()
assert BIN == (TARGET / 'reviewer-target/debug').resolve(), '仅授权reviewer-target产物'
SUFFIX = '.exe' if os.name == 'nt' else ''
HIDDEN = 0x08000000 if os.name == 'nt' else 0

class Wire:
    def __init__(self, host, port, token, caller):
        assert host == '127.0.0.1'
        self.socket = socket.create_connection((host, port), timeout=5)
        self.socket.settimeout(5)
        self.stream = self.socket.makefile('rb')
        self.events = []
        self.hello = self.rpc('hub.hello', {'token': token, 'tool_id': caller, 'version': {'major': 1, 'minor': 0}}, expected=None)
    def send(self, method, params):
        rid = str(uuid.uuid4())
        message = {'jsonrpc': '2.0', 'id': rid, 'method': method, 'params': params}
        self.socket.sendall(json.dumps(message, separators=(',', ':')).encode() + b'\n')
        return rid
    def receive(self):
        line = self.stream.readline(512 * 1024 + 2)
        assert len(line) <= 512 * 1024 + 1, 'response bound'
        return json.loads(line) if line else None
    def rpc(self, method, params, expected=0):
        rid = self.send(method, params)
        for _ in range(64):
            value = self.receive()
            assert value is not None, 'unexpected UI/management disconnect'
            if value.get('id') == rid:
                code = value.get('error', {}).get('code', 0)
                if expected is not None:
                    assert code == expected, f'{method}: code={code}, expected={expected}'
                return value
            self.events.append(value)
        raise AssertionError('bounded RPC notification limit exceeded')
    def close(self):
        self.stream.close()
        self.socket.close()

def main():
    root = TARGET / 'test-tmp' / ('plan08-ui-real-' + uuid.uuid4().hex)
    home = root / 'home'
    source = root / 'source'
    (source / 'ui').mkdir(parents=True)
    home.mkdir()
    print('OWNED_FIXTURE', root, flush=True)
    shutil.copyfile(BIN / 'examples' / ('desktop_provider' + SUFFIX), source / ('provider' + SUFFIX))
    (source / 'schema.json').write_text(json.dumps({'type': 'object', 'required': ['mode']}), encoding='utf-8')
    (source / 'output.json').write_text('{"type":"object"}', encoding='utf-8')
    (source / 'ui/index.html').write_text('<h1>Owned UI fixture</h1>', encoding='utf-8')
    (source / 'hub.tool.toml').write_text(f'''[tool]
id="com.example.ui-real"
name="UI real"
version="1.0.0"
[runtime]
kind="exe"
entry="provider{SUFFIX}"
mode="daemon"
max_concurrency=1
[events]
publishes=["desktop.cancelled"]
[[provides]]
name="run"
input="schema.json"
output="output.json"
[[ui]]
id="main"
kind="panel"
title="Local fixture"
entry="ui/index.html"
[[requires]]
capability="*"
version="*"
optional=true
''', encoding='utf-8')
    env = dict(os.environ, HUB_HOME=str(home), TMP=str(root), TEMP=str(root))
    for key in ('HUB_GITHUB_TOKEN', 'HUB_TOKEN', 'HUB_ENDPOINT', 'HUB_TOOL_ID'):
        env.pop(key, None)
    install = subprocess.run([str(BIN / ('hub' + SUFFIX)), 'install', str(source), '--json'], env=env, cwd=ROOT, capture_output=True, timeout=30, creationflags=HIDDEN)
    (root / 'install.stdout').write_bytes(install.stdout)
    (root / 'install.stderr').write_bytes(install.stderr)
    assert install.returncode == 0, f'install failed code={install.returncode}; see own fixture logs'
    parent = child = other = stop = None
    with (root / 'hubd.stdout').open('wb') as out:
        daemon = subprocess.Popen([str(BIN / ('hubd' + SUFFIX))], cwd=ROOT, env=env, stdout=out, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, creationflags=HIDDEN)
        print('OWNED_HUBD', daemon.pid, BIN / ('hubd' + SUFFIX), flush=True)
        try:
            deadline = time.monotonic() + 15
            while not (home / 'run/endpoint.json').is_file():
                assert daemon.poll() is None, 'owned daemon exited before ready'
                assert time.monotonic() < deadline, 'owned daemon endpoint timeout'
                time.sleep(.02)
            endpoint = json.loads((home / 'run/endpoint.json').read_text(encoding='utf-8'))
            assert endpoint['process_id'] == daemon.pid
            parent = Wire(endpoint['host'], endpoint['port'], endpoint['token'], 'com.hub.cli')
            assert 'result' in parent.hello
            request = {'owner': {'kind': 'tool', 'id': 'com.example.ui-real'}, 'contribution_id': 'main', 'frame_id': str(uuid.uuid4())}
            parent.rpc('hub.admin.ui.mount', dict(request, requires=['*']), expected=-32602)
            ticket = parent.rpc('hub.admin.ui.mount', request)['result']
            assert ticket['allowed_capabilities'] == ['com.example.ui-real.run']
            assert ticket['owner_version'] == '1.0.0'
            print('MOUNT', ticket['context_id'], request['frame_id'], ticket['caller_id'], 'token=[REDACTED]', flush=True)
            # 独立UI凭据不能作为主端点CLI/bootstrap凭据。
            outsider = Wire(endpoint['host'], endpoint['port'], ticket['token'], 'com.hub.cli')
            assert outsider.hello['error']['code'] == -32003
            outsider.close()
            child = Wire(ticket['host'], ticket['port'], ticket['token'], ticket['caller_id'])
            assert 'result' in child.hello
            child.rpc('hub.admin.ui.mount', request, expected=-32003)
            child.rpc('hub.data.get', {'key': 'token'}, expected=-32003)
            child.rpc('hub.invoke', {'capability': 'com.example.ui-real.run', 'input': {}}, expected=-32011)
            before = len(child.events)
            child.rpc('hub.invoke', {'capability': 'com.example.ui-real.run', 'input': {'mode': 'ok'}})
            feedback = child.events[before:]
            progress = [event['params'] for event in feedback if event.get('method') == '$/progress']
            logs = [event for event in feedback if event.get('method') == '$/log']
            assert [(p['progress'], p['message']) for p in progress] == [(.25, 'started'), (1, 'finished')]
            assert len(logs) == 1
            print('INVOKE: strict schema; real provider; ordered progress=started,finished; log=1; all feedback before terminal; no cross-type FIFO assertion', flush=True)
            invocation = child.send('hub.invoke', {'capability': 'com.example.ui-real.run', 'input': {'mode': 'slow', 'probe': str(uuid.uuid4())}})
            for _ in range(8):
                event = child.receive()
                if event.get('method') == '$/progress':
                    assert event['params']['invocation_id'] == invocation
                    break
            else:
                raise AssertionError('slow call did not enter provider')
            parent.rpc('hub.admin.ui.unmount', {'context_id': ticket['context_id'], 'frame_id': str(uuid.uuid4())}, expected=-32003)
            parent.rpc('hub.admin.ui.unmount', {'context_id': ticket['context_id'], 'frame_id': request['frame_id']})
            for _ in range(8):
                if child.receive() is None:
                    break
            else:
                raise AssertionError('unmount did not close frame')
            child.close()
            child = None
            # 同一max_concurrency=1提供方能接受新frame调用，验证前调用清退/permit归还。
            request['frame_id'] = str(uuid.uuid4())
            second = parent.rpc('hub.admin.ui.mount', request)['result']
            other = Wire(second['host'], second['port'], second['token'], second['caller_id'])
            assert 'result' in other.hello
            other.rpc('hub.invoke', {'capability': 'com.example.ui-real.run', 'input': {'mode': 'ok'}, 'timeout_ms': 2000})
            print('UNMOUNT: cross-frame rejected; pending socket closed; next independent frame succeeds on same provider concurrency=1', flush=True)
            parent.close()
            parent = None
            for _ in range(8):
                if other.receive() is None:
                    break
            else:
                raise AssertionError('parent disconnect did not revoke child')
            other.close()
            other = None
            print('PARENT DISCONNECT: child authorization revoked without manual refresh', flush=True)
        finally:
            for wire in (child, other, parent):
                if wire is not None:
                    wire.close()
            if daemon.poll() is None and (home / 'run/endpoint.json').is_file():
                try:
                    endpoint = json.loads((home / 'run/endpoint.json').read_text(encoding='utf-8'))
                    assert endpoint['process_id'] == daemon.pid
                    stop = Wire(endpoint['host'], endpoint['port'], endpoint['token'], 'com.hub.cli')
                    stop.rpc('hub.admin.stop', {})
                    stop.close()
                    daemon.wait(timeout=15)
                    print('OWNED_HUBD_STOPPED', daemon.pid, daemon.returncode, flush=True)
                except (OSError, AssertionError, subprocess.TimeoutExpired):
                    if daemon.poll() is None:
                        print('FORCED_OWNED_RECLAIM', daemon.pid, 'not tray/normal GUI exit acceptance', flush=True)
                        subprocess.run(['taskkill', '/PID', str(daemon.pid), '/T', '/F'], timeout=10, check=False, creationflags=HIDDEN, capture_output=True)
                        daemon.wait(timeout=10)
            assert daemon.poll() is not None, 'owned daemon must be reclaimed'
    print('PASS: backend private management/independent UI socket only; no iframe/native scheme/OS/macOS claim', flush=True)

if __name__ == '__main__':
    main()
