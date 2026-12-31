#!/usr/bin/env python3
"""What Ollama's app does when another program opens it behind: never opened before, and closed since.
Two ways: only "not in front", and as Ollama's own command does it, hidden and with --fast-startup.
The very first time it asks for the password of the Mac, for its command, and has no server until somebody answers:
nobody does at GitHub. So its command is there already, as with everybody who opened it once (NO_LINK=1: it is not)."""
import base64, os, pathlib, shutil, signal, subprocess, sys, time, urllib.request
TEMP = pathlib.Path(os.environ['RUNNER_TEMP'])
HOME = pathlib.Path.home()
signal.alarm(20 * 60)

def sh(*command, seconds=40):
    try:
        done = subprocess.run([str(it) for it in command], stdin=subprocess.DEVNULL, capture_output=True, text=True, errors='replace', timeout=seconds)
        return (done.stdout + done.stderr).strip()
    except subprocess.TimeoutExpired:
        return f'(no end in {seconds} s)'

def say(*words):
    print(time.strftime('%H:%M:%S'), *words, flush=True)

SWIFT = r'''
import AppKit
let id = "com.electron.ollama", mac = NSWorkspace.shared, words = CommandLine.arguments
switch words[1] {
case "open":
    guard let app = mac.urlForApplication(withBundleIdentifier: id) else { print("no such app"); exit(1) }
    let how = NSWorkspace.OpenConfiguration()
    how.activates = false
    how.addsToRecentItems = false
    how.hides = words.contains("hides")
    if words.contains("fast") { how.arguments = ["--fast-startup"] }
    let began = Date()
    mac.openApplication(at: app, configuration: how) { one, why in
        print("opened:", one?.processIdentifier ?? 0, why.map { "\($0)" } ?? "", String(format: "%.1f s", -began.timeIntervalSinceNow))
        exit(0)
    }
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 60))
    print("NOT OPENED in 60 s")
case "quit":
    for one in NSRunningApplication.runningApplications(withBundleIdentifier: id) { print("asked to end:", one.processIdentifier, one.terminate()) }
default:
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as! [[String: Any]]
    for one in all {
        let at = one["kCGWindowBounds"] as! [String: Any], layer = one["kCGWindowLayer"] as! Int
        if layer < 0 || layer > 1000 { continue }
        print("  window:", one["kCGWindowOwnerName"] ?? "?", "layer", layer, "\(at["Width"]!)x\(at["Height"]!) at \(at["X"]!),\(at["Y"]!)", one["kCGWindowName"] ?? "")
    }
    print("  in front:", mac.frontmostApplication?.localizedName ?? "nobody")
    for one in mac.runningApplications where one.bundleIdentifier == id { print("  Ollama: hidden", one.isHidden, "active", one.isActive, "in the Dock", one.activationPolicy == .regular) }
}
'''
(TEMP / 'mac.swift').write_text(SWIFT)
say('swift', sh('swiftc', '-O', '-o', TEMP / 'mac', TEMP / 'mac.swift', seconds=300))
mac = lambda *words: sh(TEMP / 'mac', *words, seconds=80)

def answers(path='version', patience=1.0):
    try:
        with urllib.request.urlopen(f'http://127.0.0.1:11434/api/{path}', timeout=patience) as answer:
            return answer.read().decode()[:200]
    except Exception:
        return None

def waits(is_so, seconds):
    began = time.time()
    while time.time() - began < seconds:
        if is_so():
            return f'after {time.time() - began:.1f} s'
        time.sleep(0.1)
    return f'NOT in {seconds} s'

def logs():
    for name in ('app.log', 'server.log'):
        file = HOME / '.ollama/logs' / name
        text = file.read_text(errors='replace').splitlines() if file.exists() else ['(none)']
        print(f'  {name}:', *(line[:260] for line in text[-14:]), sep='\n    ', flush=True)

def picture(name):
    file, small = TEMP / f'{name}.jpg', TEMP / f'{name}-s.jpg'
    sh('screencapture', '-x', '-t', 'jpg', file)
    sh('sips', '-Z', '1100', file, '--out', small)
    if small.exists():
        print('PICTURE', name)
        text = base64.b64encode(small.read_bytes()).decode()
        print(*(text[at:at + 180] for at in range(0, len(text), 180)), sep='\n')
        print('PICTURE END', flush=True)

def ends():
    say(mac('quit') or 'it does not run')
    say('nobody answers', waits(lambda: answers() is None, 30))
    left = sh('pgrep', '-il', 'ollama')
    say('left of it:', left or 'nothing')
    for line in left.splitlines():
        os.kill(int(line.split()[0]), signal.SIGKILL)
    time.sleep(2)

def trial(name, *how):
    print(f'\n== {name}: {" ".join(how) or "only not in front"}', flush=True)
    began = time.time()
    say(mac('open', *how))
    say('its server answers', waits(answers, 150), '| since the opening', f'{time.time() - began:.1f} s |', answers())
    began = time.time()
    say('its list of models:', answers('tags', 10), f'{time.time() - began:.2f} s')
    time.sleep(6)
    print(mac('look'), flush=True)
    logs()
    picture(name.replace(' ', '-'))

sh('open', '-a', 'TextEdit')
file = TEMP / 'o.zip'
print(sh('curl', '-fsSL', '--retry', '4', '-o', file, 'https://github.com/ollama/ollama/releases/latest/download/Ollama-darwin.zip', seconds=600))
print(sh('ditto', '-x', '-k', file, '/Applications', seconds=300))
print(sh('/usr/libexec/PlistBuddy', '-c', 'Print :CFBundleIdentifier', '-c', 'Print :CFBundleShortVersionString', '/Applications/Ollama.app/Contents/Info.plist'))
if not os.environ.get('NO_LINK'):
    print(sh('sudo', '-n', 'mkdir', '-p', '/usr/local/bin'), sh('sudo', '-n', 'ln', '-sfn', '/Applications/Ollama.app/Contents/Resources/ollama', '/usr/local/bin/ollama'))
time.sleep(3)
print(mac('look'), flush=True)
trial('closed', 'hides', 'fast')
print('\n== opened once more while it runs, hidden')
print(mac('open', 'hides', 'fast'))
time.sleep(4)
print(mac('look'))
picture('twice')
ends()
print('\n== opened twice within a second')
print(mac('open', 'hides', 'fast'))
time.sleep(1)
print(mac('open', 'hides', 'fast'))
time.sleep(5)
print(mac('look'))
picture('at-once')
ends()
