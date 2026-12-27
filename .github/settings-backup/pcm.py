"""Fail a KiCad update of Copperpour, retry it, and record whether the settings return.

usage: pcm.py CASE branch|published OUT   (the build that is installed first)

control       nothing running
toolbar       Settings opened with the PCB Editor toolbar button
sdk           MCP client connected
sdk-editor    MCP client connected, PCB Editor open
both          MCP client connected and Settings opened with the toolbar button
sdk-infolder  MCP client whose copperpour.exe has the plugin folder as working directory
"""

import functools
import hashlib
import http.server
import json
import platform
import shutil
import subprocess
import sys
import threading
import time
import traceback
import urllib.request
import zipfile
from pathlib import Path

import cv2
import numpy
import psutil
import win32api
import win32clipboard
import win32con
import win32gui
from PIL import Image, ImageGrab
from pywinauto import Desktop, keyboard, mouse

CASE, FROM = sys.argv[1:3]
OLD, NEW = "0.21.1", "0.21.2"
OUT = Path(sys.argv[3]).resolve()
OUT.mkdir(parents=True, exist_ok=True)
PACKAGES = OUT.parent / "packages"
BACKUPS = Path.home() / "AppData" / "Roaming" / "copperpour" / "plugin-settings"
KICAD = next(Path("C:/Program Files/KiCad").glob("*/bin"))
SERIES = KICAD.parent.name
CONFIG = Path.home() / "AppData" / "Roaming" / "kicad" / SERIES
THIRD_PARTY = Path.home() / "Documents" / "KiCad" / SERIES / "3rdparty"
PLUGIN = THIRD_PARTY / "plugins" / "com_github_copperpour_copperpour"
EXE = PLUGIN / "bin" / "copperpour.exe"
# Made-up values, only to see whether they survive.
MARK = "made-up-project"
FIELDS = {
    "log_level": "debug",
    "jlcpcb_db_path": f"C:\\{MARK}\\parts.db",
    "issue_reporting.capture": False,
}
record = {"case": CASE, "from": FROM, "steps": []}
shots = 0


def note(step, **facts):
    record["steps"].append({"step": step, **facts})
    print(f"\n##### {step}\n{json.dumps(facts, indent=1)}", flush=True)
    (OUT / "record.json").write_text(json.dumps(record, indent=1), encoding="utf-8")


def shot(name):
    global shots
    shots += 1
    ImageGrab.grab(all_screens=True).save(OUT / f"{shots:02}-{name}.png")


def snapshot(step):
    files = {}
    for path in sorted(THIRD_PARTY.rglob("*")) if THIRD_PARTY.exists() else []:
        if path.is_file():
            try:
                digest = hashlib.sha256(path.read_bytes()).hexdigest()[:12]
            except OSError as error:
                digest = str(error)
            files[str(path.relative_to(THIRD_PARTY))] = [path.stat().st_size, digest]
        else:
            files[str(path.relative_to(THIRD_PARTY)) + "\\"] = "folder"
    settings = PLUGIN / "settings.json"
    installed = CONFIG / "installed_packages.json"
    entries = json.loads(installed.read_text("utf-8"))["packages"] if installed.exists() else []
    copies = []
    roots = [Path.home() / "Documents", Path.home() / "AppData" / "Roaming", Path("C:/$Recycle.Bin")]
    roots.append(Path.home() / "AppData" / "Local" / "KiCad")
    for root in roots:
        for path in root.rglob("*"):
            try:
                if path.is_file() and path.stat().st_size < 100_000 and MARK.encode() in path.read_bytes():
                    copies.append(str(path))
            except OSError:
                pass
    note(
        step,
        files=files,
        settings_json=settings.read_text("utf-8") if settings.exists() else None,
        exe_version=version(),
        backups={p.name: p.read_text("utf-8") for p in BACKUPS.glob("*")},
        kicad_lists=[
            [e["package"]["identifier"], e["current_version"], e["repository_name"]] for e in entries
        ],
        settings_copies=copies,
    )


def version():
    if not EXE.exists():
        return None
    try:
        command = [str(EXE), "--version"]
        done = subprocess.run(command, capture_output=True, text=True, timeout=60)
        return done.stdout.strip()
    except (OSError, subprocess.SubprocessError) as error:
        return str(error)


def windows(pid):
    for _ in range(20):
        try:
            return [w for w in Desktop(backend="win32").windows(process=pid) if w.is_visible()]
        except Exception as error:  # a window closed while the list was being read
            print("windows:", error, flush=True)
            time.sleep(0.3)
    raise RuntimeError("the window list could not be read")


def clear_setup_screen():
    """Close Windows 11's first-sign-in privacy page, which covers the runner's desktop."""
    names = {"WWAHost.exe", "CloudExperienceHostBroker.exe", "UserOOBEBroker.exe"}
    closed = []
    for process in psutil.process_iter(["name"]):
        if process.info["name"] in names or "OOBE" in (process.info["name"] or ""):
            try:
                process.kill()
                closed.append(process.info["name"])
            except psutil.Error as error:
                closed.append(f"{process.info['name']}: {error}")
    time.sleep(8)
    for _ in range(5):  # the Start menu opens once the page is gone
        front = win32gui.GetForegroundWindow()
        if front and win32gui.GetClassName(front) != "Windows.UI.Core.CoreWindow":
            break
        keyboard.send_keys("{ESC}")
        time.sleep(2)
        for process in psutil.process_iter(["name"]):
            if process.info["name"] in ("StartMenuExperienceHost.exe", "SearchHost.exe"):
                try:
                    process.kill()
                except psutil.Error:
                    pass
        mouse.click(coords=(1700, 500))  # empty desktop
        time.sleep(3)
    front = win32gui.GetForegroundWindow()
    return {"closed": closed, "front": [win32gui.GetClassName(front), win32gui.GetWindowText(front)] if front else None}


def dismiss(pid):
    """Press the way out of KiCad's own start-up notices (no OpenGL, 3D previews)."""
    for window in windows(pid):
        title = window.window_text()
        if title in ("Information", "3D Model Previews"):
            for control in window.descendants(class_name="Button"):
                if control.window_text().replace("&", "") in ("OK", "Skip This Version"):
                    shot("notice")
                    print("notice:", title, [c.window_text() for c in window.descendants()], flush=True)
                    control.click()
                    time.sleep(1)
                    break


def find(pid, title, timeout=90, required=True):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        try:
            dismiss(pid)
        except Exception as error:  # the notice closed while it was being read
            print("notice:", error, flush=True)
        for window in windows(pid):
            if title.lower() in window.window_text().lower():
                return window
        time.sleep(0.5)
    if required:
        shot("missing-window")
        raise RuntimeError(f"no window {title!r}; have {[w.window_text() for w in windows(pid)]}")
    return None


def button(window, *texts, timeout=60):
    """Click the first enabled native button with one of these labels."""
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        for control in window.descendants(class_name="Button"):
            label = control.window_text().replace("&", "")
            if label in texts and control.is_visible() and control.is_enabled():
                control.click()
                return label
        time.sleep(0.5)
    shot("missing-button")
    have = [(c.window_text(), c.is_enabled()) for c in window.descendants(class_name="Button")]
    raise RuntimeError(f"no button {texts}; have {have}")


class KiCad:
    def __init__(self):
        self.process = subprocess.Popen([str(KICAD / "kicad.exe"), str(PROJECT)], cwd=OUT)
        self.pid = self.process.pid
        until = time.monotonic() + 180
        while True:
            wizard = find(self.pid, "KiCad Setup", timeout=1, required=False)
            if wizard:
                shot("setup-wizard")
                button(wizard, "Next >", "Finish")
                time.sleep(1)
                continue
            main = [w for w in windows(self.pid) if w.class_name() == "wxWindowNR"]
            main = [w for w in main if "KiCad" in w.window_text() and w.is_enabled()]
            if main:
                self.main = main[0]
                break
            if time.monotonic() > until:
                shot("no-main-window")
                raise RuntimeError(f"no main window; have {[w.window_text() for w in windows(self.pid)]}")
            time.sleep(1)
        time.sleep(5)
        shot("kicad-started")

    def board_editor(self):
        self.main.set_focus()
        keyboard.send_keys("^p")
        self.editor = find(self.pid, "PCB Editor", timeout=180)
        time.sleep(5)
        self.editor.maximize()
        time.sleep(3)
        return self.editor

    def toolbar_button(self, timeout):
        """Find Copperpour's icon in the PCB Editor's top toolbars; None when it is not there."""
        icon = Image.open(OUT / "icon.png").convert("RGBA")
        until, best = time.monotonic() + timeout, (0, None, 0)
        while time.monotonic() < until:
            self.editor.set_focus()
            time.sleep(1)
            box = self.editor.rectangle()
            area = (box.left, box.top, box.right, box.top + 170)
            screen = numpy.array(ImageGrab.grab(area).convert("RGB"))
            for size in (16, 20, 24, 28, 32, 36, 48):
                small = icon.resize((size, size), Image.LANCZOS)
                plain = Image.new("RGBA", small.size, (243, 243, 243, 255))
                plain.alpha_composite(small)
                match = cv2.matchTemplate(
                    screen, numpy.array(plain.convert("RGB")), cv2.TM_CCOEFF_NORMED
                )
                _, score, _, spot = cv2.minMaxLoc(match)
                if score > best[0]:
                    middle = (box.left + spot[0] + size // 2, box.top + spot[1] + size // 2)
                    best = (score, middle, size)
            if best[0] > 0.85:
                break
            time.sleep(4)
        note("toolbar button", found=best[0] > 0.85, score=round(best[0], 3), at=best[1], size=best[2])
        return best[1] if best[0] > 0.85 else None

    def manager(self):
        self.main.set_focus()
        keyboard.send_keys("^m")
        dialog = find(self.pid, "Plugin and Content Manager")
        until = time.monotonic() + 120
        while time.monotonic() < until and (
            not dialog.is_enabled() or find(self.pid, "Fetching", 1, required=False)
        ):
            time.sleep(1)
        time.sleep(3)
        shot("manager")
        return dialog

    def tabs(self, dialog):
        found = [c for c in dialog.descendants(class_name="SysTabControl32")]
        return [[c.get_tab_text(i) for i in range(c.tab_count())] for c in found]

    def install_file(self, dialog, package):
        button(dialog, "Install from File...")
        chooser = find(self.pid, "Install Package")
        edit = [c for c in chooser.descendants(class_name="Edit") if c.is_visible()][0]
        edit.set_edit_text(str(package))
        until = time.monotonic() + 60
        while chooser.is_visible() and time.monotonic() < until:
            try:
                edit.set_focus()
                keyboard.send_keys("{ENTER}")
            except Exception as error:
                print("file dialog:", error, flush=True)
            time.sleep(1.5)
        until = time.monotonic() + 8
        while time.monotonic() < until:
            for window in windows(self.pid):
                try:
                    yes = [c for c in window.descendants(class_name="Button") if c.window_text() == "&Yes"]
                    if yes:
                        shot("question")
                        note("KiCad asks, answered Yes", title=window.window_text())
                        yes[0].click()
                        time.sleep(1)
                        until = time.monotonic() + 5
                except Exception as error:  # the window closed while it was being read
                    print("question:", error, flush=True)
            time.sleep(0.3)
        return self.result()

    def update_from_repository(self, dialog):
        note("manager tabs", tabs=self.tabs(dialog))
        try:
            button(dialog, "Update All", timeout=15)
        except RuntimeError as error:
            return {"no_update_offered": str(error)}
        time.sleep(2)
        shot("update-pending")
        note("manager tabs after Update All", tabs=self.tabs(dialog))
        button(dialog, "Apply Pending Changes", "Apply")
        return self.result()

    def result(self):
        """KiCad's progress window: it closes itself only after a successful file install."""
        until = time.monotonic() + 420
        seen, text, gone, errors = False, None, None, []
        while time.monotonic() < until:
            error = find(self.pid, "KiCad Error", 0.1, required=False)
            if error:
                # A user has to press OK here before KiCad goes on.
                time.sleep(1)
                shot("kicad-error")
                snapshot("while KiCad shows an error")
                full = None
                try:
                    copy = [c for c in error.descendants() if c.window_text() == "&Copy"][0]
                    copy.send_message(0xF5)  # BM_CLICK; the button sits in a folded panel
                    time.sleep(1)
                    win32clipboard.OpenClipboard()
                    full = win32clipboard.GetClipboardData(win32clipboard.CF_UNICODETEXT)
                    win32clipboard.CloseClipboard()
                except Exception as problem:
                    full = f"(could not copy: {problem})"
                texts = [c.window_text() for c in error.descendants() if c.window_text()]
                errors.append({"box": texts[:2], "copied": full})
                button(error, "OK", timeout=10)
                time.sleep(1)
                gone = None
                continue
            try:
                progress = [
                    w
                    for w in windows(self.pid)
                    if any(c.window_text() == "Overall Progress" for c in w.descendants())
                ]
                close = [
                    c
                    for w in progress
                    for c in w.descendants(class_name="Button")
                    if c.window_text().replace("&", "") == "Close" and c.is_enabled()
                ]
            except Exception as error:  # the window closed while it was being read
                print("progress window:", error, flush=True)
                seen = True
                continue
            if progress:
                seen = True
                if close:
                    time.sleep(2)
                    shot("progress-finished")
                    text = self.report(progress[0])
                    close[0].click()
                    time.sleep(2)
                    seen = True
            elif seen or time.monotonic() > until - 405:
                gone = gone or time.monotonic()
                if time.monotonic() - gone > 5:
                    break
            time.sleep(0.3)
        shot("after-result")
        others = [
            [w.window_text()] + [c.window_text() for c in w.descendants() if c.window_text()][:12]
            for w in windows(self.pid)
            if "plugin and content" not in w.window_text().lower()
        ]
        return {"progress_window_seen": seen, "stayed_open": text is not None, "report": text, "errors": errors, "dialogs": others}

    def report(self, window):
        """Copy the text of the report box, which is drawn by KiCad itself."""
        boxes = [
            c
            for c in window.descendants()
            if c.is_visible() and not c.window_text() and c.rectangle().height() > 60
        ] or [c for c in window.descendants() if c.window_text() == "htmlWindow"]
        texts = []
        for box in boxes + [c for c in window.descendants() if "html" in c.window_text().lower()]:
            try:
                win32clipboard.OpenClipboard()
                win32clipboard.EmptyClipboard()
                win32clipboard.CloseClipboard()
                box.click_input()
                keyboard.send_keys("^a^c")
                time.sleep(0.5)
                win32clipboard.OpenClipboard()
                text = win32clipboard.GetClipboardData(win32clipboard.CF_UNICODETEXT)
                texts.append(text)
            except Exception as error:
                texts.append(f"({type(error).__name__}: {error})")
            finally:
                try:
                    win32clipboard.CloseClipboard()
                except Exception:
                    pass
        return max(texts, key=len, default="").splitlines()

    def close(self):
        for window in windows(self.pid):
            if "plugin and content manager" in window.window_text().lower():
                button(window, "Close", timeout=10)
                time.sleep(3)
        shot("manager-closed")
        self.main.close()
        try:
            self.process.wait(30)
        except subprocess.TimeoutExpired:
            shot("kicad-did-not-close")
            note("KiCad did not close by itself", windows=[w.window_text() for w in windows(self.pid)])
            for child in psutil.Process(self.pid).children(recursive=True):
                child.kill()
            self.process.kill()


class Settings:
    """A Settings session, started by the plugin's own launcher as the KiCad button does."""

    def __init__(self):
        python = KICAD / "python.exe"
        command = [str(python), str(PLUGIN / "settings_launcher.py"), "--no-browser"]
        self.process = subprocess.Popen(command, cwd=OUT, stdout=subprocess.PIPE, text=True)
        self.address, self.key = self.process.stdout.readline().strip().split("#", 1)
        self.events = urllib.request.urlopen(self.request("GET", "events"), timeout=600)

    def request(self, method, path, body=None):
        data = None if body is None else json.dumps(body).encode()
        headers = {"X-Settings-Token": self.key, "Content-Type": "application/json"}
        return urllib.request.Request(self.address + path, data, headers, method=method)

    def ask(self, method, path, body=None):
        with urllib.request.urlopen(self.request(method, path, body), timeout=20) as answer:
            raw = answer.read()
        return json.loads(raw) if raw else None

    def check(self):
        try:
            page = self.ask("GET", "settings")
            return {"answers": True, "path": page["path"], "revision": page["revision"][:20]}
        except OSError as error:
            return {"answers": False, "error": str(error)}

    def close(self):
        self.ask("DELETE", "settings")


class Sdk:
    """A client built with the official MCP Python SDK, holding its connection open."""

    def __init__(self, folder=OUT):
        script = Path(__file__).with_name("sdk_client.py")
        self.log = open(OUT / "sdk.log", "ab")
        self.process = subprocess.Popen(
            [sys.executable, str(script), str(EXE), str(folder)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self.log,
            text=True,
            cwd=OUT,
        )
        self.first = self.process.stdout.readline()

    def check(self):
        answer, self.first = self.first, None
        if answer is None:
            try:
                self.process.stdin.write("again\n")
                self.process.stdin.flush()
                answer = self.process.stdout.readline()
            except OSError as error:
                return {"answers": False, "error": str(error)}
        return {"answers": bool(answer), **json.loads(answer or "{}")}

    def close(self):
        self.process.stdin.close()
        self.process.wait(60)


def running():
    found = []
    for process in psutil.process_iter(["pid", "name", "exe", "cmdline"]):
        if process.info["name"] == "copperpour.exe":
            try:
                parents = [p.name() for p in process.parents()]
            except psutil.Error:
                parents = None
            found.append({"command": process.info["cmdline"], "parents": parents})
    return found


def browsers():
    names = {"msedge.exe", "chrome.exe", "firefox.exe"}
    return [p for p in psutil.process_iter(["name"]) if p.info["name"] in names]


def wait_gone(seconds):
    until = time.monotonic() + seconds
    while running() and time.monotonic() < until:
        time.sleep(1)
    return running()


def open_settings_from_toolbar(kicad):
    kicad.board_editor()
    shot("board-editor")
    spot = kicad.toolbar_button(300)
    shot("toolbar")
    if not spot:
        raise RuntimeError("Copperpour's toolbar button did not appear")
    mouse.move(spot)
    time.sleep(2)
    shot("toolbar-tooltip")
    mouse.click(coords=spot)
    until = time.monotonic() + 120
    while not running() and time.monotonic() < until:
        time.sleep(1)
    time.sleep(20)
    shot("settings-page")
    titles = [w.window_text() for w in Desktop(backend="win32").windows() if w.is_visible()]
    note("Settings opened from the toolbar", processes=running(), windows=[t for t in titles if t])
    if not running():
        raise RuntimeError("the toolbar button did not start Copperpour Settings")


def saved_fields(fields=None):
    page = Settings()
    answer = page.ask("GET", "settings")
    if fields:
        page.ask("PUT", "settings", {"revision": answer["revision"], "fields": fields})
    page.close()
    page.process.wait(30)
    return answer["fields"]


def update(kicad, name):
    result = kicad.update_from_repository(kicad.manager())
    note(name, **result)
    if "no_update_offered" in result:
        raise RuntimeError("KiCad did not offer the update, so the case proves nothing")


def serve_repository():
    """Offer the new package the way KiCad's own repository does."""
    package = PACKAGES / f"copperpour-pcm-v{NEW}-windows.zip"
    entry = json.loads(Path(__file__).with_name("package.json").read_text("utf-8"))
    base = "http://127.0.0.1:8123/"
    entry["versions"][0].update(
        version=NEW + "3",
        status="stable",  # KiCad offers no update less stable than what is installed
        download_url=base + package.name,
        download_sha256=hashlib.sha256(package.read_bytes()).hexdigest(),
        download_size=package.stat().st_size,
    )
    packages = json.dumps({"packages": [entry]}).encode()
    (PACKAGES / "packages.json").write_bytes(packages)
    listing = {
        "url": base + "packages.json",
        "sha256": hashlib.sha256(packages).hexdigest(),
        "update_time_utc": "2026-12-27 00:00:00",
        "update_timestamp": 1798329600,
    }
    repository = {
        "$schema": "https://go.kicad.org/pcm/schemas/v1#/definitions/Repository",
        "maintainer": {"name": "Test", "contact": {"web": base}},
        "name": "Test repository",
        "packages": listing,
    }
    (PACKAGES / "repository.json").write_text(json.dumps(repository))
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(PACKAGES))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 8123), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return base + "repository.json"


def main():
    global PROJECT
    try:
        mode = win32api.EnumDisplaySettings(None, win32con.ENUM_CURRENT_SETTINGS)
        mode.PelsWidth, mode.PelsHeight = 1920, 1080
        mode.Fields = win32con.DM_PELSWIDTH | win32con.DM_PELSHEIGHT
        changed = win32api.ChangeDisplaySettings(mode, 0)
    except Exception as error:
        changed = str(error)
    exe = str(KICAD / "kicad.exe")
    with open(exe, "rb") as binary:
        head = binary.read(4096)
    machine = int.from_bytes(head[int.from_bytes(head[60:64], "little") + 4 :][:2], "little")
    language = win32api.GetFileVersionInfo(exe, "\\VarFileInfo\\Translation")[0]
    key = "\\StringFileInfo\\%04x%04x\\ProductVersion" % language
    note(
        "environment",
        windows=platform.platform(),
        edition=platform.win32_edition(),
        kicad=win32api.GetFileVersionInfo(exe, key),
        kicad_machine={0x8664: "x64", 0xAA64: "arm64"}.get(machine, hex(machine)),
        screen=[changed, ImageGrab.grab().size],
    )
    with zipfile.ZipFile(PACKAGES / FROM / f"copperpour-pcm-v{OLD}-windows.zip") as package:
        (OUT / "icon.png").write_bytes(package.read("plugins/resources/icon.png"))
    demos = sorted((KICAD.parent / "share" / "kicad" / "demos").rglob("pic_programmer.kicad_pro"))
    shutil.copytree(demos[0].parent, OUT.parent / "board", dirs_exist_ok=True)
    PROJECT = OUT.parent / "board" / demos[0].name

    if sys.getwindowsversion().product_type == 1:
        note("Windows setup screen", **clear_setup_screen())
        shot("desktop")
    CONFIG.mkdir(parents=True, exist_ok=True)
    common = {
        "api": {"enable_server": True},
        "do_not_show_again": {"data_collection_prompt": True, "update_check_prompt": True},
    }
    (CONFIG / "kicad_common.json").write_text(json.dumps(common))
    repositories = [{"name": "Test repository", "url": serve_repository()}]
    app = {"system": {"check_for_kicad_updates": False}, "pcm": {"repositories": repositories}}
    (CONFIG / "kicad.json").write_text(json.dumps(app))

    kicad = KiCad()
    old = PACKAGES / FROM / f"copperpour-pcm-v{OLD}-windows.zip"
    note("install the old version in the manager", **kicad.install_file(kicad.manager(), old))
    kicad.close()
    if not EXE.exists():
        raise RuntimeError("the old version is not installed, so the case cannot run")

    defaults = saved_fields(FIELDS)
    saved = saved_fields()
    note("settings", defaults=defaults, changed={k: v for k, v in saved.items() if v != defaults[k]})
    snapshot("before the update")

    client = None
    if CASE != "control" and CASE != "toolbar":
        client = Sdk(PLUGIN if CASE == "sdk-infolder" else OUT)
    if client:
        note("client before the update", **client.check(), processes=running())
    kicad = KiCad()
    if CASE in ("toolbar", "both"):
        open_settings_from_toolbar(kicad)
    if CASE == "sdk-editor":
        kicad.board_editor()
        kicad.toolbar_button(300)
    update(kicad, "update to the new version")
    snapshot("after the update")
    left = [name for name in ("plugin.json", "settings.json") if (PLUGIN / name).exists()]
    if left or not EXE.exists():
        raise RuntimeError(f"the update did not fail as expected; left: {left}")
    note("still running after the update", processes=running())
    if client:
        note("client after the update", **client.check())
    kicad.close()
    if CASE != "control":
        note("after closing KiCad only", processes=wait_gone(15))
    if client:
        client.close()
    if CASE in ("toolbar", "both"):
        for browser in browsers():
            try:
                browser.kill()
            except psutil.Error:
                pass
    if CASE != "control":
        left = wait_gone(60)
        note("after closing the client or browser too", processes=left)
        for process in psutil.process_iter(["name"]):
            if process.info["name"] == "copperpour.exe":
                process.kill()

    kicad = KiCad()
    kicad.board_editor()
    kicad.toolbar_button(60 if CASE != "control" else 240)
    shot("toolbar-after-the-update")
    if EXE.exists():
        fresh = Sdk()
        note("new client after the update", **fresh.check())
        fresh.close()
    update(kicad, "second update to the new version")
    snapshot("after the second update")
    kicad.close()
    log = OUT / "sdk.log"
    before = log.stat().st_size if log.exists() else 0
    client = Sdk()
    note("new client after the retry", **client.check())
    client.close()
    lines = log.read_bytes()[before:].decode("utf-8", "replace").splitlines()
    note("its log", lines=[line for line in lines if "backup" in line or "configuration" in line])
    snapshot("after the server started")

    kicad = KiCad()
    open_settings_from_toolbar(kicad)  # the screenshot shows what the page says
    for browser in browsers():
        try:
            browser.kill()
        except psutil.Error:
            pass
    wait_gone(60)
    kicad.close()
    now = saved_fields()
    note(
        "settings after the retry",
        equal_defaults=now == defaults,
        equal_saved=now == saved,
        differ_from_defaults={k: v for k, v in now.items() if defaults.get(k) != v},
    )
    if now != (saved if FROM == "branch" else defaults):
        raise RuntimeError("unexpected settings after the retry")


try:
    main()
except BaseException:
    shot("error")
    note("error", trace=traceback.format_exc().splitlines())
    raise
