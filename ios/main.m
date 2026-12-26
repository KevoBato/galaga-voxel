// The iPhone app around the game: screen, touches, controllers, sound and
// ROM import. The game itself is the Rust library in ../src.
#define GLES_SILENCE_DEPRECATION
#import <AVFoundation/AVFoundation.h>
#import <GLKit/GLKit.h>
#import <GameController/GameController.h>
#import <UIKit/UIKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#include "galaga.h"

static NSString *documents(void) {
    return NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject;
}

// ------------------------------------------------------------ touch controls

/// Draws the controls and reads fingers. A finger on the left half is a stick
/// centred where it lands; one on the right half fires.
@interface ControlsView : UIView
@property(nonatomic) CGRect picture;  // where the game is drawn
@property(nonatomic) BOOL menuOpen, playing, padInUse;
@property(nonatomic) BOOL tall;  // the picture is behind the controls
@property(nonatomic) CGPoint stick;  // -1 to 1, up positive
@property(nonatomic) uint32_t held;
@property(nonatomic) uint32_t pressed;  // since the last frame
@property(nonatomic) BOOL tapped;
@property(nonatomic) CGPoint tap;
- (void)releaseAll;
@end

static const CGFloat kRadius = 52;
/// How far the stick goes. The game moves from about a third of it.
static const CGFloat kReach = 32;

@implementation ControlsView {
    UITouch *_stickTouch, *_fireTouch;
    CGPoint _stickAt, _finger;
}

- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    self.multipleTouchEnabled = YES;
    self.opaque = NO;
    self.backgroundColor = UIColor.clearColor;
    self.contentMode = UIViewContentModeRedraw;
    return self;
}

- (BOOL)upright { return self.bounds.size.height > self.bounds.size.width; }

/// Upright with the taller picture, the controls keep to the very bottom.
- (BOOL)low { return self.tall && self.upright; }

- (CGFloat)radius { return self.low ? 44 : kRadius; }

/// How much of the bottom the controls need.
- (CGFloat)depth {
    CGFloat edge = MAX(self.safeAreaInsets.bottom - 14, 8);
    return self.padInUse ? edge : edge + 2 * self.radius + 10;
}

- (CGPoint)restingStick {
    UIEdgeInsets safe = self.safeAreaInsets;
    if (self.low) {
        CGFloat edge = MAX(safe.bottom - 14, 8);
        return CGPointMake(MAX(safe.left, 12) + self.radius + 18, self.bounds.size.height - edge - self.radius);
    }
    CGFloat y = self.bounds.size.height - MAX(safe.bottom, 12) - kRadius - 18;
    return CGPointMake(MAX(safe.left, 12) + kRadius + 18, y);
}

- (CGPoint)fire {
    CGPoint p = self.restingStick;
    return CGPointMake(self.bounds.size.width - p.x, p.y);
}

- (CGRect)button:(int)i {
    if (self.low) {
        // One above the other, between the stick and the fire button.
        return CGRectMake(self.bounds.size.width / 2 - 34, self.restingStick.y - 38 + i * 42, 68, 34);
    }
    CGFloat x = MAX(self.safeAreaInsets.left, 12), y = self.upright ? CGRectGetMaxY(self.picture) + 10 : 30;
    return CGRectMake(x + i * 76, y, 68, 34);
}

- (void)setMenuOpen:(BOOL)on {
    if (on == _menuOpen) return;
    _menuOpen = on;
    [self releaseAll];
}
- (void)setTall:(BOOL)on { if (on != _tall) { _tall = on; [self setNeedsDisplay]; } }
- (void)setPlaying:(BOOL)on { if (on != _playing) { _playing = on; [self setNeedsDisplay]; } }
- (void)setPadInUse:(BOOL)on { if (on != _padInUse) { _padInUse = on; [self setNeedsDisplay]; } }

- (void)releaseAll {
    _stickTouch = _fireTouch = nil;
    _stick = CGPointZero;
    _held = 0;
    [self setNeedsDisplay];
}

- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    self.padInUse = NO;
    for (UITouch *t in touches) {
        CGPoint p = [t locationInView:self];
        if (self.menuOpen) {
            self.tapped = YES;
            self.tap = p;
        } else if (CGRectContainsPoint(CGRectInset([self button:0], -4, -8), p)) {
            _pressed |= GV_BACK;
        } else if (CGRectContainsPoint(CGRectInset([self button:1], -4, -8), p)) {
            _pressed |= GV_RB;
        } else if (p.x < self.bounds.size.width / 2) {
            if (!_stickTouch) {
                _stickTouch = t;
                _stickAt = _finger = p;
            }
        } else if (!_fireTouch) {
            _fireTouch = t;
            _held |= GV_A;
            // A tap shorter than a frame still counts.
            _pressed |= GV_A;
        }
    }
    [self setNeedsDisplay];
}

- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    if (!_stickTouch || ![touches containsObject:_stickTouch]) return;
    _finger = [_stickTouch locationInView:self];
    CGFloat dx = _finger.x - _stickAt.x;
    if (fabs(dx) > kReach) {
        // The stick follows, so turning back is always a short move.
        _stickAt.x = _finger.x - copysign(kReach, dx);
        dx = copysign(kReach, dx);
    }
    _stick = CGPointMake(dx / kReach, 0);
    [self setNeedsDisplay];
}

- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    if (_stickTouch && [touches containsObject:_stickTouch]) {
        _stickTouch = nil;
        _stick = CGPointZero;
    }
    if (_fireTouch && [touches containsObject:_fireTouch]) {
        _fireTouch = nil;
        _held &= ~GV_A;
    }
    [self setNeedsDisplay];
}

- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self touchesEnded:touches withEvent:event];
}

- (void)label:(NSString *)text at:(CGPoint)p size:(CGFloat)size {
    NSDictionary *look = @{
        NSFontAttributeName : [UIFont monospacedSystemFontOfSize:size weight:UIFontWeightBold],
        NSForegroundColorAttributeName : [UIColor colorWithWhite:1 alpha:0.8],
    };
    CGSize s = [text sizeWithAttributes:look];
    [text drawAtPoint:CGPointMake(p.x - s.width / 2, p.y - s.height / 2) withAttributes:look];
}

- (void)circle:(CGPoint)c radius:(CGFloat)r fill:(CGFloat)fill {
    UIBezierPath *path = [UIBezierPath bezierPathWithArcCenter:c radius:r startAngle:0 endAngle:2 * M_PI clockwise:YES];
    [[UIColor colorWithWhite:1 alpha:fill] setFill];
    [path fill];
    [[UIColor colorWithWhite:1 alpha:0.45] setStroke];
    path.lineWidth = 2;
    [path stroke];
}

- (void)drawRect:(CGRect)rect {
    if (self.menuOpen || self.padInUse) return;
    NSArray *names = @[ @"MENU", @"VIEW" ];
    for (int i = 0; i < 2; i++) {
        CGRect r = [self button:i];
        [[UIColor colorWithWhite:0 alpha:0.35] setFill];
        [[UIBezierPath bezierPathWithRoundedRect:r cornerRadius:10] fill];
        [self label:names[i] at:CGPointMake(CGRectGetMidX(r), CGRectGetMidY(r)) size:14];
    }
    CGPoint c = _stickTouch ? _stickAt : self.restingStick;
    [self circle:c radius:self.radius fill:0.08];
    CGPoint knob = CGPointMake(c.x + _stick.x * kReach, c.y);
    [self circle:knob radius:22 fill:_stickTouch ? 0.4 : 0.2];
    [self circle:self.fire radius:self.radius fill:_fireTouch ? 0.4 : 0.15];
    [self label:self.playing ? @"FIRE" : @"START" at:self.fire size:18];
}
@end

// --------------------------------------------------------------------- game

@interface GameController : UIViewController <GLKViewDelegate, UIDocumentPickerDelegate>
- (void)resume;
- (void)pause;
@end

@implementation GameController {
    GvApp *_app;
    const GvQueue *_queue;
    EAGLContext *_gl;
    GLKView *_screen;
    ControlsView *_controls;
    UIStackView *_setup;
    UILabel *_message;
    CADisplayLink *_link;
    CFTimeInterval _last;
    float _dt;
    AVAudioEngine *_engine;
    BOOL _active, _drawTest;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor = UIColor.blackColor;
    _drawTest = [NSProcessInfo.processInfo.arguments containsObject:@"--draw-test"];

    _gl = [[EAGLContext alloc] initWithAPI:kEAGLRenderingAPIOpenGLES3];
    _screen = [[GLKView alloc] initWithFrame:self.view.bounds context:_gl];
    _screen.drawableDepthFormat = GLKViewDrawableDepthFormat24;
    _screen.enableSetNeedsDisplay = NO;
    _screen.contentScaleFactor = UIScreen.mainScreen.nativeScale;
    _screen.delegate = self;
    [self.view addSubview:_screen];
    _controls = [[ControlsView alloc] initWithFrame:self.view.bounds];
    [self.view addSubview:_controls];

    _message = [UILabel new];
    _message.numberOfLines = 0;
    _message.textAlignment = NSTextAlignmentCenter;
    _message.textColor = UIColor.whiteColor;
    UIButton *choose = [UIButton buttonWithType:UIButtonTypeSystem];
    [choose setTitle:@"Choose galaga.zip" forState:UIControlStateNormal];
    choose.titleLabel.font = [UIFont boldSystemFontOfSize:20];
    [choose addTarget:self action:@selector(chooseZip) forControlEvents:UIControlEventTouchUpInside];
    _setup = [[UIStackView alloc] initWithArrangedSubviews:@[ _message, choose ]];
    _setup.axis = UILayoutConstraintAxisVertical;
    _setup.spacing = 24;
    _setup.translatesAutoresizingMaskIntoConstraints = NO;
    [self.view addSubview:_setup];
    [NSLayoutConstraint activateConstraints:@[
        [_setup.centerXAnchor constraintEqualToAnchor:self.view.centerXAnchor],
        [_setup.centerYAnchor constraintEqualToAnchor:self.view.centerYAnchor],
        [_setup.widthAnchor constraintLessThanOrEqualToAnchor:self.view.safeAreaLayoutGuide.widthAnchor constant:-48],
        [_setup.widthAnchor constraintLessThanOrEqualToConstant:480],
    ]];

    _link = [CADisplayLink displayLinkWithTarget:self selector:@selector(tick:)];
    _link.paused = YES;
    [_link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
    for (NSNotificationName name in @[
             AVAudioEngineConfigurationChangeNotification, AVAudioSessionInterruptionNotification,
             AVAudioSessionMediaServicesWereResetNotification
         ])
        [center addObserver:self selector:@selector(soundChanged:) name:name object:nil];
    [self openGame];
}

- (void)openGame {
    char error[1024] = "";
    const char *folder = documents().fileSystemRepresentation;
    if (!_drawTest) {
        _app = gv_open(folder, error, sizeof error);
    }
    BOOL ready = _app || _drawTest;
    _screen.hidden = _controls.hidden = !ready;
    _setup.hidden = ready;
    if (!ready)
        _message.text = error[0] ? [NSString stringWithFormat:@"That galaga.zip didn't work.\n%s", error] : @"Galaga needs your own arcade ROMs (MAME set galaga, Namco rev. B).\n\n"
                         "Choose your galaga.zip to begin.";
    if (_app) {
        _queue = gv_queue(_app);
        if (_active) [self resume];
    }
}

- (void)chooseZip {
    UIDocumentPickerViewController *picker =
        [[UIDocumentPickerViewController alloc] initForOpeningContentTypes:@[ UTTypeZIP ] asCopy:YES];
    picker.delegate = self;
    [self presentViewController:picker animated:YES completion:nil];
}

- (void)documentPicker:(UIDocumentPickerViewController *)picker didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    char error[1024] = "";
    const char *zip = urls.firstObject.fileSystemRepresentation;
    if (!zip) return;
    if (gv_install_zip(zip, documents().fileSystemRepresentation, error, sizeof error)) {
        [self openGame];
    } else {
        _message.text = [NSString stringWithFormat:@"That file didn't work.\n%s", error];
    }
}

// Upright, the picture sits above the controls; sideways, and in the remaster,
// it fills the screen.
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGSize s = self.view.bounds.size;
    CGRect r = self.view.bounds;
    if (s.height > s.width && !_controls.tall) {
        CGFloat h = MIN(s.width * 288 / 224, s.height * 0.68);
        r = CGRectMake(0, self.view.safeAreaInsets.top, s.width, floor(h));
    }
    _screen.frame = _controls.picture = r;
    _controls.frame = self.view.bounds;
    [_controls setNeedsDisplay];
    if (_drawTest) [_screen display];
}

- (void)viewSafeAreaInsetsDidChange {
    [super viewSafeAreaInsetsDidChange];
    [self.view setNeedsLayout];
}

- (void)resume {
    _active = YES;
    if (!_app) return;
    UIApplication.sharedApplication.idleTimerDisabled = YES;
    _last = 0;
    _link.paused = NO;
    [self startSound];
}

- (void)pause {
    _active = NO;
    _link.paused = YES;
    [_controls releaseAll];
    UIApplication.sharedApplication.idleTimerDisabled = NO;
    if (_app) gv_pause(_app);
    [_engine pause];
    // Drawing after leaving the screen is not allowed.
    [EAGLContext setCurrentContext:_gl];
    glFinish();
}

- (void)tick:(CADisplayLink *)link {
    CFTimeInterval now = link.targetTimestamp;
    _dt = _last > 0 ? (float)(now - _last) : 1.0f / 60;
    _last = now;
    [_screen display];
}

/// The first controller, if any, as the game's buttons.
- (BOOL)readPad:(GvInput *)input {
    for (GCController *c in GCController.controllers) {
        GCExtendedGamepad *g = c.extendedGamepad;
        if (!g) continue;
        NSString *kind = c.productCategory;
        input->pad = [kind containsString:@"Xbox"] ? 1
                     : [kind containsString:@"Dual"] ? 2
                     : [kind containsString:@"Switch"] || [kind containsString:@"Joy-Con"] ? 3 : 4;
        struct { GCControllerButtonInput *button; uint32_t bit; } all[] = {
            { g.buttonA, GV_A }, { g.buttonB, GV_B }, { g.buttonX, GV_X }, { g.buttonY, GV_Y },
            { g.leftShoulder, GV_LB }, { g.rightShoulder, GV_RB }, { g.leftTrigger, GV_LT },
            { g.rightTrigger, GV_RT }, { g.buttonOptions, GV_BACK }, { g.buttonMenu, GV_START },
            { g.leftThumbstickButton, GV_L3 }, { g.rightThumbstickButton, GV_R3 }, { g.dpad.up, GV_UP },
            { g.dpad.down, GV_DOWN }, { g.dpad.left, GV_LEFT }, { g.dpad.right, GV_RIGHT },
        };
        for (size_t i = 0; i < sizeof all / sizeof *all; i++)
            if (all[i].button.pressed) input->buttons |= all[i].bit;
        input->left[0] = g.leftThumbstick.xAxis.value;
        input->left[1] = g.leftThumbstick.yAxis.value;
        return input->buttons != 0 || hypotf(input->left[0], input->left[1]) > 0.4f;
    }
    return NO;
}

- (void)glkView:(GLKView *)view drawInRect:(CGRect)rect {
    char error[1024] = "";
    uint32_t w = (uint32_t)view.drawableWidth, h = (uint32_t)view.drawableHeight;
    if (_drawTest) {
        bool ok = gv_draw_test(w, h, error, sizeof error);
        NSLog(@"draw test %ux%u: %s", w, h, ok ? "passed" : error);
        return;
    }
    GvInput input = { 0 };
    if ([self readPad:&input]) _controls.padInUse = YES;
    if (!_controls.padInUse) {
        input.buttons |= _controls.held | _controls.pressed;
        CGPoint stick = _controls.stick;
        if (stick.x != 0) input.left[0] = stick.x;
    }
    _controls.pressed = 0;
    CGFloat scale = view.contentScaleFactor;
    if (_controls.tapped) {
        _controls.tapped = NO;
        input.tapped = 1;
        input.tap[0] = (int32_t)floor((_controls.tap.x - view.frame.origin.x) * scale);
        input.tap[1] = (int32_t)floor((_controls.tap.y - view.frame.origin.y) * scale);
    }
    if (self.view.bounds.size.width > self.view.bounds.size.height) {
        input.margin = (uint32_t)(self.view.safeAreaInsets.right * scale);
    }
    if (_controls.low) {
        input.room[0] = (uint32_t)(self.view.safeAreaInsets.top * scale);
        input.room[1] = (uint32_t)(_controls.depth * scale);
    }
    int32_t state = gv_frame(_app, &input, _dt, w, h, error, sizeof error);
    if (state < 0) {
        _link.paused = YES;
        _screen.hidden = _controls.hidden = YES;
        _setup.hidden = NO;
        _message.text = [NSString stringWithFormat:@"The graphics didn't start.\n%s", error];
        return;
    }
    _controls.playing = (state & GV_PLAYING) != 0;
    _controls.menuOpen = (state & GV_MENU_OPEN) != 0;
    BOOL tall = (state & GV_TALL) != 0;
    if (tall != _controls.tall) {
        _controls.tall = tall;
        [self.view setNeedsLayout];
    }
}

// -------------------------------------------------------------------- sound

- (void)startSound {
    AVAudioSession *session = AVAudioSession.sharedInstance;
    [session setCategory:AVAudioSessionCategoryPlayback error:nil];
    [session setPreferredIOBufferDuration:0.008 error:nil];
    [session setActive:YES error:nil];
    if (!_engine) {
        const GvQueue *queue = _queue;
        AVAudioFormat *mono = [[AVAudioFormat alloc] initStandardFormatWithSampleRate:48000 channels:1];
        AVAudioSourceNode *source = [[AVAudioSourceNode alloc]
            initWithFormat:mono
               renderBlock:^OSStatus(BOOL *silent, const AudioTimeStamp *when, AVAudioFrameCount count,
                                     AudioBufferList *out) {
                 gv_sound(queue, out->mBuffers[0].mData, count);
                 return noErr;
               }];
        _engine = [AVAudioEngine new];
        [_engine attachNode:source];
        [_engine connect:source to:_engine.mainMixerNode format:mono];
    }
    NSError *error = nil;
    if (!_engine.running && ![_engine startAndReturnError:&error]) NSLog(@"no sound: %@", error);
}

/// Headphones came or went, or a call ended: sound stops until restarted.
- (void)soundChanged:(NSNotification *)note {
    dispatch_async(dispatch_get_main_queue(), ^{
        if ([note.name isEqual:AVAudioSessionMediaServicesWereResetNotification]) self->_engine = nil;
        if (self->_active && self->_app) [self startSound];
    });
}

- (BOOL)prefersStatusBarHidden { return YES; }
- (UIRectEdge)preferredScreenEdgesDeferringSystemGestures { return UIRectEdgeAll; }
@end

// ---------------------------------------------------------------------- app

@interface SceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic, strong) UIWindow *window;
@end

@implementation SceneDelegate {
    GameController *_game;
}
- (void)scene:(UIScene *)scene
    willConnectToSession:(UISceneSession *)session
                 options:(UISceneConnectionOptions *)options {
    _game = [GameController new];
    self.window = [[UIWindow alloc] initWithWindowScene:(UIWindowScene *)scene];
    self.window.rootViewController = _game;
    [self.window makeKeyAndVisible];
}
- (void)sceneDidBecomeActive:(UIScene *)scene { [_game resume]; }
- (void)sceneWillResignActive:(UIScene *)scene { [_game pause]; }
@end

@interface AppDelegate : UIResponder <UIApplicationDelegate>
@end

@implementation AppDelegate
@end

int main(int argc, char *argv[]) {
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass(AppDelegate.class));
    }
}
