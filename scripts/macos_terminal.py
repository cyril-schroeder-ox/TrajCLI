"""macOS Terminal appearance API, shared by the launcher and optional companion.

Remote titles are data. Neither titles nor terminal contents enter script source.
The companion only reads selected-tab identities/titles, never screen text/history.
"""

import ctypes as C
import ctypes.util
import json
import subprocess
import sys

FONT_NAME = "ProteinViewGeometry-Regular"
SCRIPT = r"""
on run argv
    set targetTTY to item 1 of argv
    if application "Terminal" is not running then
        if (count of argv) is greater than or equal to 4 then return "missing"
        error "Terminal is not running."
    end if
    tell application "Terminal"
        repeat with w in windows
            repeat with t in tabs of w
                set matchesWindow to true
                if (count of argv) is greater than or equal to 4 then set matchesWindow to (id of w as text) is item 4 of argv
                if (tty of t is targetTTY) and matchesWindow then
                    if (count of argv) is 1 then
                        return (font name of t) & linefeed & (font size of t as text)
                    end if
                    set requestedFont to item 2 of argv
                    set requestedSize to item 3 of argv
                    if (count of argv) is 5 then
                        if (font name of t) is not "ProteinViewGeometry-Regular" then return "unchanged"
                        set requestedFont to item 3 of argv
                        set requestedSize to item 5 of argv
                    end if
                    set oldFont to font name of t
                    set oldSize to font size of t
                    set sharedProfile to current settings of t
                    set profileFont to font name of sharedProfile
                    set profileSize to font size of sharedProfile
                    try
                        set font name of t to requestedFont
                        set font size of t to (requestedSize as integer)
                        if (font name of sharedProfile is not profileFont) or (font size of sharedProfile is not profileSize) then
                            error "Terminal would change a shared profile; font switching was undone."
                        end if
                    on error messageText number messageNumber
                        try
                            set font name of sharedProfile to profileFont
                            set font size of sharedProfile to profileSize
                            set font name of t to oldFont
                            set font size of t to oldSize
                        end try
                        error messageText number messageNumber
                    end try
                    return font name of t
                end if
            end repeat
        end repeat
    end tell
    if (count of argv) is greater than or equal to 4 then return "missing"
    error "Cannot find the Terminal tab for this TTY. Run the wrapper locally in macOS Terminal."
end run
"""


def font_available():
    if sys.platform != "darwin":
        raise RuntimeError(
            "This optional helper is for macOS; run proteinview-md normally on Linux."
        )
    cf = C.CDLL(ctypes.util.find_library("CoreFoundation"))
    ct = C.CDLL(ctypes.util.find_library("CoreText"))
    cf.CFStringCreateWithCString.argtypes = [C.c_void_p, C.c_char_p, C.c_uint32]
    cf.CFStringCreateWithCString.restype = C.c_void_p
    cf.CFStringGetCString.argtypes = [C.c_void_p, C.c_char_p, C.c_long, C.c_uint32]
    cf.CFStringGetCString.restype = C.c_bool
    cf.CFRelease.argtypes = [C.c_void_p]
    ct.CTFontCreateWithName.argtypes = [C.c_void_p, C.c_double, C.c_void_p]
    ct.CTFontCreateWithName.restype = C.c_void_p
    ct.CTFontCopyPostScriptName.argtypes = [C.c_void_p]
    ct.CTFontCopyPostScriptName.restype = C.c_void_p
    name = cf.CFStringCreateWithCString(None, FONT_NAME.encode(), 0x08000100)
    font = ct.CTFontCreateWithName(name, 12, None)
    actual = ct.CTFontCopyPostScriptName(font)
    buffer = C.create_string_buffer(1024)
    cf.CFStringGetCString(actual, buffer, len(buffer), 0x08000100)
    for obj in (actual, font, name):
        cf.CFRelease(obj)
    return buffer.value.decode() == FONT_NAME


def terminal(*args):
    result = subprocess.run(
        ["/usr/bin/osascript", "-e", SCRIPT, "--", *args],
        text=True,
        capture_output=True,
        timeout=5,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.strip())
    return result.stdout.rstrip("\n")


TABS_SCRIPT = r"""
const app = Application('com.apple.Terminal');
if (!app.running()) {
    JSON.stringify([]);
} else {
    JSON.stringify(app.windows().map(function (w) {
        const t = w.selectedTab();
        return {window: w.id(), tty: t.tty(), title: w.name(), font: t.fontName(), size: t.fontSize()};
    }));
}
"""


def selected_tabs():
    result = subprocess.run(
        ["/usr/bin/osascript", "-l", "JavaScript", "-e", TABS_SCRIPT],
        text=True,
        capture_output=True,
        timeout=5,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.strip())
    records = json.loads(result.stdout)
    if not isinstance(records, list):
        raise RuntimeError("Invalid Terminal window response")
    return records
