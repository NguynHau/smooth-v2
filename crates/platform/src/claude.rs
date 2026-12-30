//! Handing a question to the Claude app: its link writes the text in a new session, and Enter sends it. Enter is only pressed when the
//! very text stands in the chat box and that box has the keyboard, so nothing can end up in another window or conversation.
use crate::{keys, util, wins};
use smooth_core::search::{chat_box, ChatBox};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Its window, when it is in front.
fn in_front() -> Option<isize> {
    let h = wins::foreground();
    let path = util::process_path(wins::pid(util::hwnd(h)))?.to_lowercase();
    path.ends_with("\\claude.exe").then_some(h)
}

/// The chat boxes in a window and what is written in them.
fn boxes(a: &IUIAutomation, h: isize) -> Result<Vec<(IUIAutomationElement, String)>> {
    unsafe {
        let fields = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_EditControlTypeId.0.into())?;
        let all = a.ElementFromHandle(util::hwnd(h))?.FindAll(TreeScope_Descendants, &fields)?;
        let one = |i| -> Result<Option<(IUIAutomationElement, String)>> {
            let e = all.GetElement(i)?;
            if !e.CurrentClassName()?.to_string().contains("ProseMirror") {
                return Ok(None);
            }
            let text = e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)?.DocumentRange()?.GetText(-1)?;
            Ok(Some((e, text.to_string())))
        };
        Ok((0..all.Length()?).filter_map(|i| one(i).ok().flatten()).collect())
    }
}

/// Wait for the new session that `carried` was written in, and send `whole` there. The clipboard holds `whole` if the link could not
/// carry all of it. `false` if it was not sent. Takes long, so not for the thread of the interface.
pub fn send(whole: &str, carried: &str) -> bool {
    let Ok(a) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else { return false };
    // It may have to start first.
    let end = Instant::now() + Duration::from_secs(30);
    let mut filled = false;
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(150));
        let Some(h) = in_front() else { continue };
        let found = boxes(&a, h).unwrap_or_default().into_iter().map(|(e, t)| (e, chat_box(&t, whole, carried)));
        let Some((e, what)) = found.into_iter().find(|b| b.1 != ChatBox::Other) else { continue };
        if !unsafe { e.CurrentHasKeyboardFocus() }.is_ok_and(|b| b.as_bool()) {
            let _ = unsafe { e.SetFocus() };
            continue;
        }
        // Looking took a moment, and a held Enter would repeat.
        if keys::busy() || in_front() != Some(h) {
            continue;
        }
        if what == ChatBox::Whole {
            if !keys::shortcut(&[], VK_RETURN) {
                continue;
            }
            // Gone from the box means sent.
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end {
                std::thread::sleep(Duration::from_millis(150));
                if boxes(&a, h).is_ok_and(|b| b.iter().all(|b| chat_box(&b.1, whole, carried) != ChatBox::Whole)) {
                    return true;
                }
            }
            return false;
        }
        if !filled && keys::shortcut(&[VK_CONTROL], VK_A) {
            std::thread::sleep(Duration::from_millis(50));
            filled = in_front() == Some(h) && keys::shortcut(&[VK_CONTROL], VK_V);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
    /// Only looks. Needs the Claude app with a conversation on the screen.
    #[test]
    #[ignore]
    fn the_chat_box_is_found() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let a: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.unwrap();
        println!("in front: {}", in_front().is_some());
        let mut h = None;
        while let Ok(w) = unsafe { FindWindowExW(None, h, w!("Chrome_WidgetWin_1"), None) } {
            h = Some(w);
            if !util::process_path(wins::pid(w)).is_some_and(|p| p.to_lowercase().ends_with("\\claude.exe")) {
                continue;
            }
            for _ in 0..3 {
                let t = Instant::now();
                let n: Vec<_> = boxes(&a, util::id(w)).unwrap().iter().map(|b| b.1.chars().count()).collect();
                println!("lengths {n:?} in {:?}", t.elapsed());
                std::thread::sleep(Duration::from_millis(300));
            }
        }
    }
}
