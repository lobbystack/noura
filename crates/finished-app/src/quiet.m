// Loaded only into a test copy of Noura on someone's own Mac, never into the
// app people install. It hands the copy its input through AppKit, so the
// tests move neither the real pointer nor the keyboard focus, and keeps the
// window drawing while other windows cover it.
//
// Commands come one per line through the pipe NOURA_QUIET names. Points are
// on screen, from the top left:
//   m <kind> <x> <y> <clicks>            a mouse event, an NSEventType
//   s <x> <y> <points>                   a scroll
//   k <down> <code> <flags> <hex utf-8>  a key
//   f <code> <flags>                     the modifiers held
//   q                                    quit
#import <AppKit/AppKit.h>
#import <objc/runtime.h>
#import <sys/time.h>

// With NOURA_CLOCK, the copy starts at that second, so the calendar and
// tasks look the same on every day. Only the date moves, not the timers.
static time_t shift;
static int clock_shifted(clockid_t clock, struct timespec *time) {
  int result = clock_gettime(clock, time);
  if (clock == CLOCK_REALTIME) time->tv_sec += shift;
  return result;
}
static int day_shifted(struct timeval *time, void *zone) {
  int result = gettimeofday(time, zone);
  if (time) time->tv_sec += shift;
  return result;
}
__attribute__((used, section("__DATA,__interpose"))) static const struct {
  const void *with, *instead_of;
} replaced[] = {{clock_shifted, clock_gettime}, {day_shifted, gettimeofday}};

static NSWindowOcclusionState visible(id self, SEL _cmd) { return NSWindowOcclusionStateVisible; }
static void ignore(id self, SEL _cmd) {}
static NSInteger (*button_number)(id, SEL);
static NSInteger button(NSEvent *event, SEL _cmd) {
  NSEventType kind = event.type;
  BOOL right = kind == NSEventTypeRightMouseDown || kind == NSEventTypeRightMouseUp;
  return right ? 1 : button_number(event, _cmd);
}

static NSWindow *window(void) {
  NSWindow *best = nil;
  for (NSWindow *each in NSApp.windows)
    if (each.isVisible && each.frame.size.height > best.frame.size.height) best = each;
  return best;
}

static NSPoint place(double x, double y) {
  double top = NSMaxY(NSScreen.screens.firstObject.frame);
  return [window() convertPointFromScreen:NSMakePoint(x, top - y)];
}

static void mouse(NSEventType kind, double x, double y, int clicks) {
  NSWindow *target = window();
  NSView *view = target.contentView;
  NSEvent *event = [NSEvent mouseEventWithType:kind location:place(x, y) modifierFlags:0
                                     timestamp:NSProcessInfo.processInfo.systemUptime
                                  windowNumber:target.windowNumber context:nil eventNumber:0
                                    clickCount:clicks pressure:1];
  switch (kind) {
    case NSEventTypeMouseMoved: [view mouseMoved:event]; break;
    case NSEventTypeLeftMouseDown: [view mouseDown:event]; break;
    case NSEventTypeLeftMouseUp: [view mouseUp:event]; break;
    case NSEventTypeLeftMouseDragged: [view mouseDragged:event]; break;
    case NSEventTypeRightMouseDown: [view rightMouseDown:event]; break;
    case NSEventTypeRightMouseUp: [view rightMouseUp:event]; break;
    default: break;
  }
}

static void scroll(double x, double y, int points) {
  mouse(NSEventTypeMouseMoved, x, y, 0);
  CGEventRef event = CGEventCreateScrollWheelEvent(NULL, kCGScrollEventUnitPixel, 1, points);
  CGEventSetIntegerValueField(event, kCGScrollWheelEventIsContinuous, 1);
  [window().contentView scrollWheel:[NSEvent eventWithCGEvent:event]];
  CFRelease(event);
}

static void key(NSEventType kind, unsigned short code, NSEventModifierFlags flags, NSString *text) {
  NSWindow *target = window();
  NSView *view = target.contentView;
  NSEvent *event = [NSEvent keyEventWithType:kind location:NSZeroPoint modifierFlags:flags
                                   timestamp:NSProcessInfo.processInfo.systemUptime
                                windowNumber:target.windowNumber context:nil characters:text
                 charactersIgnoringModifiers:text isARepeat:NO keyCode:code];
  if (kind == NSEventTypeFlagsChanged) [view flagsChanged:event];
  else if (kind == NSEventTypeKeyDown) [view keyDown:event];
  else [view keyUp:event];
}

static NSString *text_of(const char *hex) {
  NSMutableData *bytes = [NSMutableData data];
  unsigned int byte;
  for (; hex[0] && hex[1] && sscanf(hex, "%2x", &byte) == 1; hex += 2) {
    unsigned char each = byte;
    [bytes appendBytes:&each length:1];
  }
  return [[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding] ?: @"";
}

static void run(const char *line) {
  int kind, clicks, points, down;
  unsigned int code;
  unsigned long flags;
  double x, y;
  char hex[64] = "";
  if (sscanf(line, "m %d %lf %lf %d", &kind, &x, &y, &clicks) == 4) mouse(kind, x, y, clicks);
  else if (sscanf(line, "s %lf %lf %d", &x, &y, &points) == 3) scroll(x, y, points);
  else if (sscanf(line, "k %d %u %lu %63s", &down, &code, &flags, hex) >= 3)
    key(down ? NSEventTypeKeyDown : NSEventTypeKeyUp, code, flags, text_of(hex));
  else if (sscanf(line, "f %u %lu", &code, &flags) == 2)
    key(NSEventTypeFlagsChanged, code, flags, @"");
  else if (line[0] == 'q') [NSApp terminate:nil];
}

static void replace(Class class, SEL selector, IMP with) {
  Method method = class_getInstanceMethod(class, selector);
  if (method) method_setImplementation(method, with);
}

__attribute__((constructor)) static void start(void) {
  const char *pipe = getenv("NOURA_QUIET");
  if (!pipe) return;
  const char *clock = getenv("NOURA_CLOCK");
  if (clock) shift = atol(clock) - time(NULL);
  static id activity;
  activity = [NSProcessInfo.processInfo beginActivityWithOptions:NSActivityUserInitiated
                                                          reason:@"Noura's tests"];
  replace(NSWindow.class, @selector(occlusionState), (IMP)visible);
  replace(NSApplication.class, @selector(activateIgnoringOtherApps:), (IMP)ignore);
  replace(NSApplication.class, NSSelectorFromString(@"activate"), (IMP)ignore);
  button_number = (void *)method_getImplementation(
      class_getInstanceMethod(NSEvent.class, @selector(buttonNumber)));
  replace(NSEvent.class, @selector(buttonNumber), (IMP)button);
  char *path = strdup(pipe);
  dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
    // Open for writing too, so the pipe never ends between two writers.
    FILE *commands = fopen(path, "r+");
    char line[256];
    while (commands && fgets(line, sizeof line, commands)) {
      char *copy = strdup(line);
      dispatch_sync(dispatch_get_main_queue(), ^{ run(copy); });
      free(copy);
    }
  });
}
