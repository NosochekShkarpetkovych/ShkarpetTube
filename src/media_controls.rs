use crate::player::controller::{Player, PlayerHandle, player};
use futures::{StreamExt, channel::mpsc};
use gpui_kit::{App, Entity, Subscription, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton as Button, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::{HSTRING, factory};

#[derive(Default)]
struct Published {
    video: Option<(String, String)>,
    playback: Option<(MediaPlaybackStatus, bool, bool)>,
}

impl Published {
    fn update(&mut self, transport: &SystemMediaTransportControls, player: &Player) -> windows::core::Result<()> {
        let video = player.video.as_ref().map(|v| (v.title.as_str(), v.channel_name.as_str()));
        let previous = self.video.as_ref().map(|(title, artist)| (title.as_str(), artist.as_str()));
        if video != previous {
            let display = transport.DisplayUpdater()?;
            if let Some((title, channel)) = video {
                display.SetType(MediaPlaybackType::Video)?;
                let properties = display.VideoProperties()?;
                properties.SetTitle(&HSTRING::from(title))?;
                properties.SetSubtitle(&HSTRING::from(channel))?;
                display.Update()?;
            } else {
                display.ClearAll()?;
            }
            self.video = video.map(|(title, channel)| (title.to_owned(), channel.to_owned()));
        }
        let status = if video.is_none() || player.error.is_some() {
            MediaPlaybackStatus::Closed
        } else if player.eof {
            MediaPlaybackStatus::Stopped
        } else if player.paused {
            MediaPlaybackStatus::Paused
        } else {
            MediaPlaybackStatus::Playing
        };
        let next = player.queue_pos.is_some_and(|i| i + 1 < player.queue.len());
        let previous = player.queue_pos.is_some_and(|i| i > 0);
        if self.playback != Some((status, next, previous)) {
            transport.SetIsEnabled(status != MediaPlaybackStatus::Closed)?;
            transport.SetIsPlayEnabled(status != MediaPlaybackStatus::Closed)?;
            transport.SetIsPauseEnabled(status != MediaPlaybackStatus::Closed)?;
            transport.SetIsNextEnabled(next)?;
            transport.SetIsPreviousEnabled(previous)?;
            transport.SetPlaybackStatus(status)?;
            self.playback = Some((status, next, previous));
        }
        Ok(())
    }
}

/// Keep the WinRT interface in one owner. Observer callbacks borrow it on the
/// GPUI thread instead of each keeping another independently-lived COM clone.
struct MediaControls {
    transport: SystemMediaTransportControls,
    published: Published,
}

fn observe_player(
    active: &Entity<Player>,
    controls: &Rc<RefCell<MediaControls>>,
    cx: &mut App,
) -> Subscription {
    {
        let mut state = controls.borrow_mut();
        let MediaControls { transport, published } = &mut *state;
        let _ = published.update(transport, active.read(cx));
    }
    let controls = Rc::clone(controls);
    cx.observe(active, move |entity, cx| {
        let mut controls = controls.borrow_mut();
        let MediaControls { transport, published } = &mut *controls;
        let _ = published.update(transport, entity.read(cx));
    })
}

pub(crate) fn init(window: &Window, cx: &mut App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
    let Ok(interop) = factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>() else { return };
    // SAFETY: the HWND belongs to the live main window on this thread.
    let Ok(transport) = (unsafe { interop.GetForWindow::<SystemMediaTransportControls>(HWND(handle.hwnd.get() as _)) }) else {
        return;
    };

    let controls = Rc::new(RefCell::new(MediaControls {
        transport,
        published: Published::default(),
    }));
    let stopping = Arc::new(AtomicBool::new(false));

    let (send, mut buttons) = mpsc::unbounded();
    let event_stopping = Arc::clone(&stopping);
    let handler = TypedEventHandler::<SystemMediaTransportControls, SystemMediaTransportControlsButtonPressedEventArgs>::new(move |_, event| {
        // Event delivery can race with application shutdown. Do not enqueue new
        // work after teardown has started.
        if !event_stopping.load(Ordering::Acquire) {
            if let Some(event) = event.as_ref() {
                if let Ok(button) = event.Button() {
                    let _ = send.unbounded_send(button);
                }
            }
        }
        Ok(())
    });
    let Ok(token) = controls.borrow().transport.ButtonPressed(&handler) else { return };

    let active = player(cx);
    let binding = Rc::new(RefCell::new(Some((
        active.entity_id(),
        observe_player(&active, &controls, cx),
    ))));
    let observed_controls = Rc::clone(&controls);
    let observed_binding = Rc::clone(&binding);
    let observed_stopping = Arc::clone(&stopping);
    let global_binding = Rc::new(RefCell::new(Some(cx.observe_global::<PlayerHandle>(move |cx| {
        if observed_stopping.load(Ordering::Acquire) {
            return;
        }
        let active = player(cx);
        let active_id = active.entity_id();
        let mut binding = observed_binding.borrow_mut();
        if binding.as_ref().map(|(id, _)| *id) != Some(active_id) {
            *binding = Some((active_id, observe_player(&active, &observed_controls, cx)));
        }
    }))));

    let task_stopping = Arc::clone(&stopping);
    cx.spawn(async move |cx| {
        while let Some(button) = buttons.next().await {
            if task_stopping.load(Ordering::Acquire) {
                break;
            }
            let _ = cx.update(|cx| {
                if task_stopping.load(Ordering::Acquire) {
                    return;
                }
                player(cx).update(cx, |p, cx| {
                    if p.video.is_none() {
                        return;
                    }
                    match button {
                        Button::Play if p.eof => p.toggle_pause(cx),
                        Button::Play => p.set_paused(false, cx),
                        Button::Pause => p.set_paused(true, cx),
                        Button::Next => {
                            if let Some(index) = p.queue_pos.filter(|i| i + 1 < p.queue.len()) {
                                p.play_queue_index(index + 1, cx);
                            }
                        }
                        Button::Previous => {
                            if let Some(index) = p.queue_pos.filter(|i| *i > 0) {
                                p.play_queue_index(index - 1, cx);
                            }
                        }
                        _ => return,
                    }
                    cx.notify();
                });
            });
        }
    }).detach();

    // Quiesce observers before revoking the WinRT event. The same owner remains
    // alive until the callback finishes, so COM Release cannot race a player
    // observer still issuing methods on the transport interface.
    cx.on_app_quit(move |_| {
        stopping.store(true, Ordering::Release);
        global_binding.borrow_mut().take();
        binding.borrow_mut().take();
        let controls = controls.borrow();
        let _ = controls.transport.RemoveButtonPressed(token);
        let _ = controls.transport.SetIsEnabled(false);
        std::future::ready(())
    }).detach();
}
