"""真实插件运行清单与UI发行身份绑定；只操作本轮target夹具，不是WebView验收。"""
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import time
import uuid

HELPERS = runpy.run_path(str(Path(__file__).with_name('plan08_ui_sessions.py')))
Wire = HELPERS['Wire']
ROOT, TARGET, BIN = (HELPERS[key] for key in ('ROOT', 'TARGET', 'BIN'))
SUFFIX, HIDDEN = (HELPERS[key] for key in ('SUFFIX', 'HIDDEN'))
PLUGIN = 'com.example.ui-plugin'


def manifest(version, requires):
    text = f'''entry="plugin{SUFFIX}"
runtime="exe"
[plugin]
id="{PLUGIN}"
name="UI plugin runtime binding"
version="{version}"
[[implements]]
extension="ui"
id="panel"
[[ui]]
kind="panel"
id="main"
title="Runtime-bound panel"
entry="ui/index.html"
[[ui]]
kind="menu"
id="menu"
title="Runtime-bound menu"
entry="ui/index.html"
[[ui]]
kind="tool_action"
id="action"
title="Runtime-bound action"
entry="ui/index.html"
'''
    for capability in requires:
        text += f'[[requires]]\ncapability="{capability}"\nversion="^1.0"\n'
    return text


def main():
    root = TARGET / 'test-tmp' / ('plan08-plugin-ui-binding-' + uuid.uuid4().hex)
    home, source = root / 'home', root / 'plugin-source'
    home.mkdir(parents=True)
    (source / 'ui').mkdir(parents=True)
    shutil.copyfile(BIN / ('hub_cli_external_plugin_fixture' + SUFFIX), source / ('plugin' + SUFFIX))
    (source / 'ui/index.html').write_text('<h1>Runtime bound</h1>', encoding='utf-8')
    plugin_manifest = source / 'hub.plugin.toml'
    plugin_manifest.write_text(manifest('1.0.0', []), encoding='utf-8')
    env = dict(os.environ, HUB_HOME=str(home), TMP=str(root), TEMP=str(root))
    for key in ('HUB_GITHUB_TOKEN', 'HUB_TOKEN', 'HUB_ENDPOINT', 'HUB_TOOL_ID'):
        env.pop(key, None)
    print('OWNED_FIXTURE', root, flush=True)
    cli_number = 0

    def cli(*args):
        nonlocal cli_number
        cli_number += 1
        result = subprocess.run([str(BIN / ('hub' + SUFFIX)), *map(str, args), '--json'], cwd=ROOT, env=env, capture_output=True, timeout=30, creationflags=HIDDEN)
        (root / f'cli-{cli_number}.stdout').write_bytes(result.stdout)
        (root / f'cli-{cli_number}.stderr').write_bytes(result.stderr)
        assert result.returncode == 0, f'owned CLI step {cli_number} exit={result.returncode}; see fixture logs'

    targets = ['com.example.ui-target-a', 'com.example.ui-target-b']
    for tool_id in targets:
        tool = root / tool_id
        tool.mkdir()
        shutil.copyfile(BIN / 'examples' / ('desktop_provider' + SUFFIX), tool / ('provider' + SUFFIX))
        (tool / 'input.json').write_text('{"type":"object","required":["mode"]}', encoding='utf-8')
        (tool / 'output.json').write_text('{"type":"object"}', encoding='utf-8')
        (tool / 'hub.tool.toml').write_text(f'''[tool]
id="{tool_id}"
name="Target"
version="1.0.0"
[runtime]
kind="exe"
entry="provider{SUFFIX}"
mode="daemon"
max_concurrency=1
[[provides]]
name="run"
input="input.json"
output="output.json"
''', encoding='utf-8')
        cli('install', tool)
    cli('dev', 'link', source)
    parent = child = None
    with (root / 'hubd.stdout').open('wb') as log:
        daemon = subprocess.Popen([str(BIN / ('hubd' + SUFFIX))], cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, creationflags=HIDDEN)
        print('OWNED_HUBD', daemon.pid, BIN / ('hubd' + SUFFIX), flush=True)
        try:
            deadline = time.monotonic() + 15
            while not (home / 'run/endpoint.json').is_file():
                assert daemon.poll() is None and time.monotonic() < deadline, 'owned endpoint startup failed'
                time.sleep(.02)
            endpoint = json.loads((home / 'run/endpoint.json').read_text(encoding='utf-8'))
            assert endpoint['process_id'] == daemon.pid
            parent = Wire(endpoint['host'], endpoint['port'], endpoint['token'], 'com.hub.cli')
            assert 'result' in parent.hello

            def mount(expected_scope=None, expected=0):
                request = {'owner': {'kind': 'plugin', 'id': PLUGIN}, 'contribution_id': 'main', 'frame_id': str(uuid.uuid4())}
                result = parent.rpc('hub.admin.ui.mount', request, expected=expected)
                if expected:
                    return None, None
                ticket = result['result']
                assert ticket['allowed_capabilities'] == expected_scope
                connection = Wire(ticket['host'], ticket['port'], ticket['token'], ticket['caller_id'])
                assert 'result' in connection.hello
                return connection, ticket

            def closed(connection):
                # revoke ack不是排空receipt；必须等实际EOF才继续证明新scope/并发。
                assert connection.receive() is None, 'old plugin lease must close within socket budget'
                connection.close()

            def reload():
                stopped = parent.rpc('hub.admin.plugin.set', {'id': PLUGIN, 'enabled': False})['result']
                assert stopped['runtime_state'] == 'disabled'
                started = parent.rpc('hub.admin.plugin.set', {'id': PLUGIN, 'enabled': True})['result']
                assert started['runtime_state'] == 'running', 'explicit reload must actually start plugin'

            def descriptors(expected_version):
                status = parent.rpc('hub.admin.status', {})['result']
                assert not status.get('ui_panel_descriptors_error'), 'descriptor enumeration must succeed'
                items = [item for item in status.get('ui_panel_descriptors', []) if item['owner'] == {'kind': 'plugin', 'id': PLUGIN}]
                if expected_version is None:
                    assert not items, 'stale/disabled plugin must not advertise a trusted contribution'
                else:
                    assert len(items) == 1 and items[0]['owner_version'] == expected_version
                    assert items[0]['contribution_id'] == 'main'
                    assert set(items[0]) == {'owner', 'owner_version', 'contribution_id', 'title'}, 'no path, entry, token, endpoint or caller in public descriptor'

            def all_kinds(version, scope, selected=None):
                status = parent.rpc('hub.admin.status', {})['result']
                assert not status.get('ui_contribution_descriptors_error')
                items = [item for item in status['ui_contribution_descriptors'] if item['owner'] == {'kind': 'plugin', 'id': PLUGIN}]
                assert [item['kind'] for item in items] == ['panel', 'menu', 'tool_action']
                assert items[2]['eligible_tool_ids'] == ([selected] if selected else [])
                for kind, identifier in [('menu', 'menu'), ('tool_action', 'action')]:
                    request = {'owner': {'kind': 'plugin', 'id': PLUGIN}, 'contribution_kind': kind, 'owner_version': version, 'contribution_id': identifier, 'frame_id': str(uuid.uuid4())}
                    # 缺/旧上下文和错kind均不得借入口位置取得权限。
                    parent.rpc('hub.admin.ui.mount', dict(request, contribution_kind='panel'), expected=-32003)
                    if kind == 'tool_action':
                        parent.rpc('hub.admin.ui.mount', request, expected=-32003)
                        request['tool_context'] = {'toolId': selected or targets[0], 'version': '1.0.0'}
                        if not selected:
                            parent.rpc('hub.admin.ui.mount', request, expected=-32003)
                            continue
                        parent.rpc('hub.admin.ui.mount', dict(request, tool_context={'toolId': selected, 'version': '0.9.0'}), expected=-32003)
                    ticket = parent.rpc('hub.admin.ui.mount', request)['result']
                    assert ticket['contribution_kind'] == kind and ticket['allowed_capabilities'] == scope
                    wire = Wire(ticket['host'], ticket['port'], ticket['token'], ticket['caller_id'])
                    try:
                        wire.rpc('hub.admin.stop', {}, expected=-32003)
                        if selected:
                            wire.rpc('hub.invoke', {'capability': selected + '.run', 'input': {'mode': 'ok'}})
                            wire.rpc('hub.invoke', {'capability': next(item for item in targets if item != selected) + '.run', 'input': {'mode': 'ok'}}, expected=-32003)
                        parent.rpc('hub.admin.ui.unmount', {'context_id': ticket['context_id'], 'frame_id': request['frame_id']})
                        assert wire.receive() is None, 'ack alone is not EOF'
                    finally:
                        wire.close()
                print('KINDS: trusted runtime', version, 'same caller scope; exact kind/context; menu/action native socket EOF', flush=True)

            child, ticket = mount([])
            assert ticket['owner_version'] == '1.0.0'
            descriptors('1.0.0')
            all_kinds('1.0.0', [])
            child.rpc('hub.invoke', {'capability': targets[0] + '.run', 'input': {'mode': 'ok'}}, expected=-32003)
            child.rpc('hub.admin.ui.mount', {}, expected=-32003)
            plugin_manifest.write_text(manifest('1.1.0', [targets[0] + '.run']), encoding='utf-8')
            descriptors(None)
            closed(child)
            child = None
            mount(expected=-32003)
            # 正式dev link更新DB版本仍不能覆盖旧进程实际身份。
            cli('dev', 'link', source)
            mount(expected=-32003)
            print('VERSION DRIFT: old EOF; new grant denied before and after DB relink while old process still runs', flush=True)
            reload()
            child, ticket = mount([targets[0] + '.run'])
            assert ticket['owner_version'] == '1.1.0'
            descriptors('1.1.0')
            all_kinds('1.1.0', [targets[0] + '.run'], targets[0])
            child.rpc('hub.invoke', {'capability': targets[0] + '.run', 'input': {'mode': 'ok'}})
            child.rpc('hub.invoke', {'capability': targets[1] + '.run', 'input': {'mode': 'ok'}}, expected=-32003)
            plugin_manifest.write_text(manifest('1.1.0', [targets[1] + '.run']), encoding='utf-8')
            descriptors(None)
            closed(child)
            child = None
            mount(expected=-32003)
            print('SAME VERSION REQUIRES DRIFT: old EOF; new grant denied despite matching version/path/DB/running state', flush=True)
            reload()
            child, ticket = mount([targets[1] + '.run'])
            descriptors('1.1.0')
            all_kinds('1.1.0', [targets[1] + '.run'], targets[1])
            child.rpc('hub.invoke', {'capability': targets[0] + '.run', 'input': {'mode': 'ok'}}, expected=-32003)
            child.rpc('hub.invoke', {'capability': targets[1] + '.run', 'input': {'mode': 'ok'}})
            child.rpc('hub.admin.stop', {}, expected=-32003)
            # 原字节/版本/登记路径完全未变，正式重启的运行session仍须使旧授权失效。
            reload()
            try:
                child.send('hub.catalog.list', {})
            except OSError:
                pass  # 远端可能已关闭写端；下方仍必须观测真实EOF。
            closed(child)
            child = None
            child, _ = mount([targets[1] + '.run'])
            print('GENERATION: identical descriptor reload closes old caller; new runtime identity grants fresh caller', flush=True)
            # 同一已运行版本重新link到另一个本轮根，不能用新登记路径冒充运行根。
            other = root / 'other-plugin-source'
            shutil.copytree(source, other)
            cli('dev', 'link', other)
            closed(child)
            child = None
            mount(expected=-32003)
            reload()
            child, _ = mount([targets[1] + '.run'])
            child.rpc('hub.invoke', {'capability': targets[1] + '.run', 'input': {'mode': 'ok'}})
            print('ROOT DRIFT: registry path change revokes old lease; explicit stop/reload starts and grants actual new root', flush=True)
            print('PASS: real plugin lifecycle, full runtime descriptor and generation binding; strict scope and management denial; no browser/OS claim', flush=True)
        finally:
            for wire in (child, parent):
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
                        print('FORCED_OWNED_RECLAIM', daemon.pid, 'not normal GUI exit acceptance', flush=True)
                        subprocess.run(['taskkill', '/PID', str(daemon.pid), '/T', '/F'], timeout=10, check=False, creationflags=HIDDEN, capture_output=True)
                        daemon.wait(timeout=10)
            assert daemon.poll() is not None, 'owned daemon must be reclaimed'


if __name__ == '__main__':
    main()
