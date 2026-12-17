//! iOS: files that start the app ("Open with" / Share > Borealis while Borealis is not running).
//!
//! On the scene lifecycle (every iOS 27 app) a URL that launches the app arrives once, in the connection options of
//! `scene:willConnectToSession:options:`; `scene:openURLContexts:` is only called for a scene that is already
//! connected (a warm open). tao 0.37 (Tauri 2.12) reads only the second, so a cold open copied the file to
//! `Documents/Inbox` and nothing was imported. tao 0.38 reads the connection options itself; until Tauri moves to it,
//! [`install`] wraps tao's scene delegate method: the original runs first, then the launch URLs go to the same queue
//! the warm path fills ([`crate::content_preview::push_opened_urls`]), which the UI drains once it has its settings.
//! `tests::the_workaround_goes_when_tao_reads_launch_urls` fails when the lock file moves past tao 0.37, so the two
//! cannot both queue a file.
//!
//! The `unsafe` here is the Objective-C runtime: replacing one method implementation of a class tao registered, on the
//! main thread before `UIApplicationMain`, and calling the original with the arguments UIKit passed.

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSArray, NSString, NSURL};
use std::sync::OnceLock;

/// `-[TaoSceneDelegate scene:willConnectToSession:options:]`.
type WillConnect = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
    *mut AnyObject,
);

static ORIGINAL: OnceLock<WillConnect> = OnceLock::new();

/// Wrap tao's scene connection so the URLs that launched the app are queued. Call after the Tauri app is built (tao
/// registers its delegate classes when the event loop is created) and before it runs.
pub fn install() {
    if ORIGINAL.get().is_some() {
        return;
    }
    let Some(class) = AnyClass::get(c"TaoSceneDelegate") else {
        tracing::warn!(
            "open with: no TaoSceneDelegate class, files that start the app are not queued"
        );
        return;
    };
    let Some(method) = class.instance_method(sel!(scene:willConnectToSession:options:)) else {
        tracing::warn!("open with: TaoSceneDelegate has no scene connection method");
        return;
    };
    // SAFETY: the method has exactly the `WillConnect` signature (UISceneDelegate), so the IMP may be called as one.
    let original = unsafe { std::mem::transmute::<Imp, WillConnect>(method.implementation()) };
    if ORIGINAL.set(original).is_err() {
        return;
    }
    // SAFETY: `will_connect` has the method's signature; this runs on the main thread before any scene connects.
    unsafe {
        method.set_implementation(std::mem::transmute::<WillConnect, Imp>(will_connect));
    }
}

unsafe extern "C-unwind" fn will_connect(
    this: *mut AnyObject,
    cmd: Sel,
    scene: *mut AnyObject,
    session: *mut AnyObject,
    options: *mut AnyObject,
) {
    if let Some(original) = ORIGINAL.get() {
        // SAFETY: the arguments are the ones UIKit passed to this method.
        unsafe { original(this, cmd, scene, session, options) };
    }
    // SAFETY: `options` is the UISceneConnectionOptions UIKit passed (or null).
    let urls = unsafe { options.as_ref() }
        .map(launch_urls)
        .unwrap_or_default();
    let parsed: Vec<tauri::Url> = urls.iter().filter_map(|u| u.parse().ok()).collect();
    crate::content_preview::push_opened_urls(&parsed);
}

/// The absolute strings of `options.URLContexts` (nil when the app was launched without a URL).
fn launch_urls(options: &AnyObject) -> Vec<String> {
    // SAFETY: UISceneConnectionOptions.URLContexts is an NSSet<UIOpenURLContext *> or nil; allObjects is an NSArray.
    let contexts: Option<Retained<AnyObject>> = unsafe { msg_send![options, URLContexts] };
    let Some(contexts) = contexts else {
        return Vec::new();
    };
    let all: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*contexts, allObjects] };
    all.iter()
        .filter_map(|context| {
            // SAFETY: each element is a UIOpenURLContext, whose URL is an NSURL.
            let url: Option<Retained<NSURL>> = unsafe { msg_send![&*context, URL] };
            url.and_then(|u| u.absoluteString())
                .map(|s: Retained<NSString>| s.to_string())
        })
        .collect()
}
