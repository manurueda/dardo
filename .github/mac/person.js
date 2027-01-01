// A new Mac as a person has it: the pointer is not on the menu bar, and somebody has clicked once. Without that click
// macOS 26 lets every app that gets one of Dardo's come over the window of the user, and with the pointer on the menu bar
// the app that was in front last takes the keys for a moment.
ObjC.import('CoreGraphics')
function run() {
  // The screen of those with a chip of Apple is 1024 x 768, and there that place lies in the windows that the tests open. macOS tells
  // a window of a pointer in it, and a test that hears of a move nobody made is red.
  const {width, height} = $.CGDisplayBounds($.CGMainDisplayID()).size
  const at = width > 1300 ? $.CGPointMake(960, 600) : $.CGPointMake(width / 2, height / 2)
  const [moved, down, up, left, hid] = [5, 1, 2, 0, 0]
  $.CGWarpMouseCursorPosition(at)
  for (const kind of [moved, down, up]) {
    $.CGEventPost(hid, $.CGEventCreateMouseEvent(null, kind, at, left))
    delay(0.1)
  }
  return `clicked ${$.CGEventSourceSecondsSinceLastEventType(1, down).toFixed(1)} s ago`
}
