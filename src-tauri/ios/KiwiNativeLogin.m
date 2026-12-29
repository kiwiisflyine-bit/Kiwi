#import <Foundation/Foundation.h>
#import <UIKit/UIKit.h>
#import <WebKit/WebKit.h>

typedef void (*KiwiLoginCallback)(const char *kind, const char *cookies, void *ctx);

static NSString *const kKiwiDesktopSafariUA =
    @"Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15";

static NSString *const kKiwiLoginURL =
    @"https://accounts.google.com/ServiceLogin?service=youtube&continue=https://music.youtube.com";

@interface KiwiLoginViewController : UIViewController <WKNavigationDelegate>
@property (nonatomic, copy) NSString *sessionKind;
@property (nonatomic, assign) KiwiLoginCallback callback;
@property (nonatomic, assign) void *callbackCtx;
@property (nonatomic, strong) WKWebView *webView;
@property (nonatomic, assign) BOOL finished;
@property (nonatomic, assign) BOOL polling;
@property (nonatomic, assign) BOOL hasResult;
@property (nonatomic, copy) NSString *pendingCookies;
@end

@implementation KiwiLoginViewController

- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor = [UIColor colorWithRed:0.059 green:0.071 blue:0.063 alpha:1.0];

    UIView *header = [[UIView alloc] init];
    header.translatesAutoresizingMaskIntoConstraints = NO;
    header.backgroundColor = [UIColor colorWithRed:0.090 green:0.110 blue:0.098 alpha:1.0];
    [self.view addSubview:header];

    UIView *divider = [[UIView alloc] init];
    divider.translatesAutoresizingMaskIntoConstraints = NO;
    divider.backgroundColor = [UIColor colorWithWhite:1.0 alpha:0.08];
    [header addSubview:divider];

    UILabel *titleLabel = [[UILabel alloc] init];
    titleLabel.translatesAutoresizingMaskIntoConstraints = NO;
    BOOL isPremium = [self.sessionKind isEqualToString:@"premium"];
    titleLabel.text = isPremium ? @"Sign in: Premium Account" : @"Sign in: Primary Account";
    titleLabel.textColor = [UIColor whiteColor];
    titleLabel.font = [UIFont systemFontOfSize:16.0 weight:UIFontWeightSemibold];
    [header addSubview:titleLabel];

    UIButton *closeBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    closeBtn.translatesAutoresizingMaskIntoConstraints = NO;
    [closeBtn setTitle:@"Close" forState:UIControlStateNormal];
    [closeBtn setTitleColor:[UIColor colorWithRed:0.545 green:0.878 blue:0.306 alpha:1.0] forState:UIControlStateNormal];
    closeBtn.titleLabel.font = [UIFont systemFontOfSize:15.0 weight:UIFontWeightSemibold];
    [closeBtn addTarget:self action:@selector(handleClose) forControlEvents:UIControlEventTouchUpInside];
    [header addSubview:closeBtn];

    WKWebViewConfiguration *config = [[WKWebViewConfiguration alloc] init];
    // Isolated in-memory cookie store per sign-in sheet (works on iOS 15+, keeps Primary & Premium isolated).
    config.websiteDataStore = [WKWebsiteDataStore nonPersistentDataStore];

    WKWebView *wv = [[WKWebView alloc] initWithFrame:CGRectZero configuration:config];
    wv.translatesAutoresizingMaskIntoConstraints = NO;
    wv.customUserAgent = kKiwiDesktopSafariUA;
    wv.navigationDelegate = self;
    wv.opaque = NO;
    wv.backgroundColor = self.view.backgroundColor;
    self.webView = wv;
    [self.view addSubview:wv];

    UILayoutGuide *safe = self.view.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [header.topAnchor constraintEqualToAnchor:safe.topAnchor],
        [header.leadingAnchor constraintEqualToAnchor:self.view.leadingAnchor],
        [header.trailingAnchor constraintEqualToAnchor:self.view.trailingAnchor],
        [header.heightAnchor constraintEqualToConstant:52.0],

        [titleLabel.leadingAnchor constraintEqualToAnchor:header.leadingAnchor constant:16.0],
        [titleLabel.centerYAnchor constraintEqualToAnchor:header.centerYAnchor],
        [titleLabel.trailingAnchor constraintLessThanOrEqualToAnchor:closeBtn.leadingAnchor constant:-12.0],

        [closeBtn.trailingAnchor constraintEqualToAnchor:header.trailingAnchor constant:-16.0],
        [closeBtn.centerYAnchor constraintEqualToAnchor:header.centerYAnchor],

        [divider.leadingAnchor constraintEqualToAnchor:header.leadingAnchor],
        [divider.trailingAnchor constraintEqualToAnchor:header.trailingAnchor],
        [divider.bottomAnchor constraintEqualToAnchor:header.bottomAnchor],
        [divider.heightAnchor constraintEqualToConstant:1.0 / [UIScreen mainScreen].scale],

        [wv.topAnchor constraintEqualToAnchor:header.bottomAnchor],
        [wv.leadingAnchor constraintEqualToAnchor:self.view.leadingAnchor],
        [wv.trailingAnchor constraintEqualToAnchor:self.view.trailingAnchor],
        [wv.bottomAnchor constraintEqualToAnchor:self.view.bottomAnchor],
    ]];

    NSURL *url = [NSURL URLWithString:kKiwiLoginURL];
    if (url) {
        [wv loadRequest:[NSURLRequest requestWithURL:url]];
    }
}

- (void)viewDidDisappear:(BOOL)animated {
    [super viewDidDisappear:animated];
    if (self.isBeingDismissed && !self.finished) {
        [self invokeCallbackWithCookies:(self.hasResult ? self.pendingCookies : nil)];
    }
}

- (void)handleClose {
    if (self.finished) {
        return;
    }
    [self finishWithCookies:nil];
}

- (void)invokeCallbackWithCookies:(NSString *)cookieHeader {
    if (self.finished) {
        return;
    }
    self.finished = YES;
    self.polling = NO;

    KiwiLoginCallback cb = self.callback;
    void *ctx = self.callbackCtx;
    NSString *kind = [self.sessionKind copy] ?: @"primary";
    self.callback = NULL;
    self.callbackCtx = NULL;

    if (cb) {
        cb(kind.UTF8String, cookieHeader ? cookieHeader.UTF8String : NULL, ctx);
    }
}

- (void)finishWithCookies:(NSString *)cookieHeader {
    if (self.finished) {
        return;
    }
    self.hasResult = YES;
    self.pendingCookies = [cookieHeader copy];
    [self.webView stopLoading];
    self.webView.navigationDelegate = nil;

    __weak typeof(self) weakSelf = self;
    [self dismissViewControllerAnimated:YES completion:^{
        __strong typeof(weakSelf) strongSelf = weakSelf;
        if (strongSelf) {
            [strongSelf invokeCallbackWithCookies:strongSelf.pendingCookies];
        }
    }];
}

- (void)webView:(WKWebView *)webView didFinishNavigation:(WKNavigation *)navigation {
    if (self.finished || self.polling) {
        return;
    }
    NSString *host = webView.URL.host.lowercaseString ?: @"";
    if (![host containsString:@"music.youtube.com"]) {
        return;
    }

    // Hide YouTube Music "Get the app" promo banners and dismiss prompts.
    NSString *dismissPromo =
        @"(function(){"
         "var s=document.createElement('style');"
         "s.textContent='ytmusic-app-promo-renderer,#smart-banner,.smart-banner,[aria-label*=\"YouTube Music app\"],tp-yt-paper-dialog[aria-label*=\"app\"]{display:none!important}';"
         "document.head.appendChild(s);"
         "var dismiss=function(){"
         "var els=document.querySelectorAll('button,tp-yt-paper-button,yt-button-shape button,button[role=\"button\"]');"
         "for(var i=0;i<els.length;i++){"
         "var t=(els[i].textContent||'').trim().toLowerCase();"
         "if(t==='not now'||t==='skip'){els[i].click();break;}"
         "}};"
         "dismiss();setTimeout(dismiss,1200);"
         "})();";
    [webView evaluateJavaScript:dismissPromo completionHandler:nil];

    self.polling = YES;
    [self pollCookiesWithAttempt:1];
}

- (void)pollCookiesWithAttempt:(NSInteger)attempt {
    if (self.finished || !self.webView) {
        return;
    }
    __weak typeof(self) weakSelf = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.0 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        __strong typeof(weakSelf) strongSelf = weakSelf;
        if (!strongSelf || strongSelf.finished || !strongSelf.webView) {
            return;
        }
        WKHTTPCookieStore *store = strongSelf.webView.configuration.websiteDataStore.httpCookieStore;
        [store getAllCookies:^(NSArray<NSHTTPCookie *> *cookies) {
            dispatch_async(dispatch_get_main_queue(), ^{
                __strong typeof(weakSelf) s = weakSelf;
                if (!s || s.finished) {
                    return;
                }

                // Matches Nugget's CookieHarvest invariant: keep ONLY youtube.com cookies
                // (never mix .google.com cookies into overlapping SID/HSID/SSID names).
                NSMutableDictionary<NSString *, NSString *> *ytCookies = [NSMutableDictionary dictionary];
                NSString *googleFallbackSapisid = nil;

                for (NSHTTPCookie *cookie in cookies) {
                    if (cookie.value.length == 0 || cookie.name.length == 0) {
                        continue;
                    }
                    NSString *domain = cookie.domain.lowercaseString ?: @"";
                    if ([domain containsString:@"youtube.com"]) {
                        ytCookies[cookie.name] = cookie.value;
                    } else if ([domain containsString:@"google."]) {
                        if (!googleFallbackSapisid &&
                            ([cookie.name isEqualToString:@"__Secure-3PSAPISID"] ||
                             [cookie.name isEqualToString:@"SAPISID"])) {
                            googleFallbackSapisid = cookie.value;
                        }
                    }
                }

                BOOL hasYtSapisid =
                    (ytCookies[@"SAPISID"].length > 0) ||
                    (ytCookies[@"__Secure-3PSAPISID"].length > 0);
                if (!hasYtSapisid && googleFallbackSapisid.length > 0) {
                    ytCookies[@"SAPISID"] = googleFallbackSapisid;
                    hasYtSapisid = YES;
                }
                BOOL hasRotating =
                    (ytCookies[@"__Secure-1PSIDTS"].length > 0) ||
                    (ytCookies[@"__Secure-3PSIDTS"].length > 0);

                BOOL ready = hasYtSapisid && ((hasRotating && attempt >= 3) || attempt >= 15);
                if (ready || (attempt >= 25 && hasYtSapisid)) {
                    NSMutableArray<NSString *> *pairs = [NSMutableArray arrayWithCapacity:ytCookies.count];
                    [ytCookies enumerateKeysAndObjectsUsingBlock:^(NSString *k, NSString *v, BOOL *stop) {
                        [pairs addObject:[NSString stringWithFormat:@"%@=%@", k, v]];
                    }];
                    NSString *header = [pairs componentsJoinedByString:@"; "];
                    [s finishWithCookies:header];
                } else if (attempt < 25) {
                    [s pollCookiesWithAttempt:attempt + 1];
                } else {
                    // Timeout without a valid SAPISID — let the user close or retry inside the sheet.
                    s.polling = NO;
                }
            });
        }];
    });
}

@end

static UIViewController *kiwi_top_view_controller(void) {
    UIApplication *app = [UIApplication sharedApplication];
    UIWindow *keyWindow = nil;

    for (UIScene *scene in app.connectedScenes) {
        if (scene.activationState != UISceneActivationStateForegroundActive ||
            ![scene isKindOfClass:[UIWindowScene class]]) {
            continue;
        }
        UIWindowScene *windowScene = (UIWindowScene *)scene;
        for (UIWindow *window in windowScene.windows) {
            if (window.isKeyWindow) {
                keyWindow = window;
                break;
            }
        }
        if (keyWindow) {
            break;
        }
    }

    if (!keyWindow) {
        for (UIScene *scene in app.connectedScenes) {
            if (![scene isKindOfClass:[UIWindowScene class]]) {
                continue;
            }
            UIWindowScene *windowScene = (UIWindowScene *)scene;
            if (windowScene.windows.count > 0) {
                keyWindow = windowScene.windows.firstObject;
                break;
            }
        }
    }

    UIViewController *top = keyWindow.rootViewController;
    while (top.presentedViewController && !top.presentedViewController.isBeingDismissed) {
        top = top.presentedViewController;
    }
    return top;
}

void kiwi_open_ios_login(const char *kind, KiwiLoginCallback cb, void *ctx) {
    // Copy kind before leaving the caller's stack frame / CString lifetime.
    NSString *kindStr = kind ? [NSString stringWithUTF8String:kind] : @"primary";
    if (![kindStr isEqualToString:@"premium"]) {
        kindStr = @"primary";
    }

    dispatch_async(dispatch_get_main_queue(), ^{
        UIViewController *presenter = kiwi_top_view_controller();
        if (!presenter) {
            if (cb) {
                cb(kindStr.UTF8String, NULL, ctx);
            }
            return;
        }

        KiwiLoginViewController *vc = [[KiwiLoginViewController alloc] init];
        vc.sessionKind = kindStr;
        vc.callback = cb;
        vc.callbackCtx = ctx;
        vc.modalPresentationStyle = UIModalPresentationFullScreen;
        [presenter presentViewController:vc animated:YES completion:nil];
    });
}
