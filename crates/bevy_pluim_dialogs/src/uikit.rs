//! The iOS backend: `UIAlertController` for the question and the save name,
//! `UIDocumentPickerViewController` to open and to export.
//!
//! Each dialog is built and presented on the main thread (a block on the main
//! dispatch queue), and the `async` function waits on a [`oneshot`] the dialog
//! completes, so no thread blocks while it is up. A dialog that cannot be
//! presented, or is released without a choice, completes with nothing.

use super::mapping::{answer_for, picker_types, save_path, take_hidden, topmost};
use super::oneshot::{self, Receiver, Sender};
use super::{Answer, ExportOptions, FileType, Level, OpenOptions, Question, SaveOptions};
use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, extern_methods};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString, NSURL};
use objc2_ui_kit::{
    UIAlertAction, UIAlertActionStyle, UIAlertController, UIAlertControllerStyle, UIApplication,
    UIDocumentPickerDelegate, UIDocumentPickerViewController, UIViewController, UIWindowScene,
};
use objc2_uniform_type_identifiers::UTType;
use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

pub(super) async fn open_file(options: OpenOptions) -> Option<PathBuf> {
    on_main(move |mtm, sender| open(mtm, &options, sender)).await
}

pub(super) async fn save_file(options: SaveOptions) -> Option<PathBuf> {
    on_main(move |mtm, sender| save(mtm, &options, sender)).await
}

pub(super) async fn export_file(options: ExportOptions) -> io::Result<bool> {
    let destination = on_main(move |mtm, sender| export(mtm, &options, sender)).await;
    Ok(destination.is_some())
}

pub(super) async fn ask(question: Question) -> Answer {
    let safe = question.safe_answer;
    on_main(move |mtm, sender| question_alert(mtm, &question, sender))
        .await
        .unwrap_or(safe)
}

/// Runs `present` on the main thread with a sender for its dialog's result. The
/// receiver ends with `None` when `present` drops the sender unused.
fn on_main<T: Send + 'static>(
    present: impl FnOnce(MainThreadMarker, Sender<T>) + Send + 'static,
) -> Receiver<T> {
    let (sender, receiver) = oneshot::channel();
    DispatchQueue::main().exec_async(move || {
        if let Some(mtm) = MainThreadMarker::new() {
            present(mtm, sender);
        }
    });
    receiver
}

/// A sender the buttons of one dialog share; the first to answer takes it.
type Slot<T> = Rc<Cell<Option<Sender<T>>>>;

fn complete<T>(slot: &Slot<T>, value: Option<T>) {
    if let Some(sender) = slot.take()
        && let Some(value) = value
    {
        sender.send(value);
    }
}

/// The view controller to present from: the topmost one of the key window.
fn presenting_controller(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
    let mut scenes = UIApplication::sharedApplication(mtm)
        .connectedScenes()
        .to_vec();
    scenes.sort_by_key(|scene| scene.activationState().0);
    let mut fallback = None;
    for scene in scenes {
        let Ok(scene) = scene.downcast::<UIWindowScene>() else {
            continue;
        };
        for window in scene.windows() {
            let Some(root) = window.rootViewController() else {
                continue;
            };
            if window.isKeyWindow() {
                return Some(topmost_of(root));
            }
            fallback.get_or_insert(root);
        }
    }
    fallback.map(topmost_of)
}

fn topmost_of(root: Retained<UIViewController>) -> Retained<UIViewController> {
    topmost(
        root,
        |controller| controller.presentedViewController(),
        |controller| controller.isBeingDismissed(),
    )
}

/// Presents `controller`; `false` when there is nothing to present from.
/// `UIKit` may still refuse, which it only logs.
fn present(mtm: MainThreadMarker, controller: &UIViewController) -> bool {
    let Some(from) = presenting_controller(mtm) else {
        return false;
    };
    from.presentViewController_animated_completion(controller, true, None);
    true
}

fn action(
    title: &str,
    style: UIAlertActionStyle,
    mtm: MainThreadMarker,
    handler: impl Fn() + 'static,
) -> Retained<UIAlertAction> {
    let block = RcBlock::new(move |_: ptr::NonNull<UIAlertAction>| handler());
    UIAlertAction::actionWithTitle_style_handler(
        Some(&NSString::from_str(title)),
        style,
        Some(&block),
        mtm,
    )
}

/// The question: the safe answer is the cancel button, the other one is
/// destructive for a warning.
fn question_alert(mtm: MainThreadMarker, question: &Question, sender: Sender<Answer>) {
    let alert = UIAlertController::alertControllerWithTitle_message_preferredStyle(
        Some(&NSString::from_str(&question.title)),
        Some(&NSString::from_str(&question.text)),
        UIAlertControllerStyle::Alert,
        mtm,
    );
    let slot: Slot<Answer> = Rc::new(Cell::new(Some(sender)));
    let safe = question.safe_answer;
    let other_style = match question.level {
        Level::Info => UIAlertActionStyle::Default,
        Level::Warning => UIAlertActionStyle::Destructive,
    };
    for (chose_safe, style) in [(false, other_style), (true, UIAlertActionStyle::Cancel)] {
        let answer = answer_for(safe, chose_safe);
        let slot = Rc::clone(&slot);
        alert.addAction(&action(answer_title(answer), style, mtm, move || {
            complete(&slot, Some(answer));
        }));
    }
    present(mtm, &alert);
}

const fn answer_title(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "Yes",
        Answer::No => "No",
    }
}

/// The save dialog: a name field prefilled with the suggestion, Save and Cancel.
fn save(mtm: MainThreadMarker, options: &SaveOptions, sender: Sender<PathBuf>) {
    let title = options.picker.title.as_deref().unwrap_or("Save");
    let alert = UIAlertController::alertControllerWithTitle_message_preferredStyle(
        Some(&NSString::from_str(title)),
        None,
        UIAlertControllerStyle::Alert,
        mtm,
    );
    alert.addTextFieldWithConfigurationHandler(None);
    if let Some(field) = alert.textFields().and_then(|fields| fields.firstObject()) {
        field.setText(
            options
                .file_name
                .as_deref()
                .map(NSString::from_str)
                .as_deref(),
        );
    }
    let slot: Slot<PathBuf> = Rc::new(Cell::new(Some(sender)));
    let cancel_slot = Rc::clone(&slot);
    alert.addAction(&action(
        "Cancel",
        UIAlertActionStyle::Cancel,
        mtm,
        move || {
            complete(&cancel_slot, None);
        },
    ));
    let weak_alert = Weak::from_retained(&alert);
    let folder = options.picker.start_folder.clone();
    let filters = options.picker.filters.clone();
    alert.addAction(&action(
        "Save",
        UIAlertActionStyle::Default,
        mtm,
        move || {
            let name = weak_alert
                .load()
                .and_then(|alert| alert.textFields())
                .and_then(|fields| fields.firstObject())
                .and_then(|field| field.text())
                .map(|text| text.to_string());
            let path = name.and_then(|name| save_path(folder.as_deref(), &name, &filters));
            complete(&slot, path);
        },
    ));
    present(mtm, &alert);
}

/// The type a [`FileType`] names, when the system knows it.
fn content_type(file_type: &FileType) -> Option<Retained<UTType>> {
    match file_type {
        FileType::Extension(extension) => {
            UTType::typeWithFilenameExtension(&NSString::from_str(extension))
        }
        FileType::Identifier(identifier) => {
            UTType::typeWithIdentifier(&NSString::from_str(identifier))
        }
    }
}

/// A document picker that has not answered yet.
struct Pending {
    id: u64,
    picker: Weak<UIDocumentPickerViewController>,
    delegate: Retained<PickerDelegate>,
    sender: Sender<PathBuf>,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// How long a picker without a presenter gets to appear before it counts as refused.
const APPEAR_TIMEOUT: Duration = Duration::from_secs(3);

thread_local! {
    /// The pickers that have not answered: a picker holds its delegate weakly,
    /// so the delegates live here until then.
    static PICKERS: RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
    /// The delegate that answered last. The picker is still calling it, so it is
    /// released when the next one answers.
    static RETIRED: RefCell<Option<Retained<PickerDelegate>>> = const { RefCell::new(None) };
}

define_class!(
    /// Completes a document picker with the picked URL's path, or with nothing.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BevyPluimDocumentPickerDelegate"]
    struct PickerDelegate;

    unsafe impl NSObjectProtocol for PickerDelegate {}

    unsafe impl UIDocumentPickerDelegate for PickerDelegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn did_pick(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            let path = urls
                .firstObject()
                .and_then(|url| url.path())
                .map(|path| PathBuf::from(path.to_string()));
            self.finish(path);
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn was_cancelled(&self, _picker: &UIDocumentPickerViewController) {
            self.finish(None);
        }
    }
);

impl PickerDelegate {
    extern_methods!(
        #[unsafe(method(new))]
        fn new(mtm: MainThreadMarker) -> Retained<Self>;
    );

    /// Answers the picker this delegate belongs to.
    fn finish(&self, path: Option<PathBuf>) {
        let entry = PICKERS.with(|pickers| {
            let mut pickers = pickers.borrow_mut();
            let index = pickers
                .iter()
                .position(|pending| ptr::eq(&raw const *pending.delegate, self))?;
            Some(pickers.swap_remove(index))
        });
        let Some(Pending {
            delegate, sender, ..
        }) = entry
        else {
            return;
        };
        if let Some(path) = path {
            sender.send(path);
        }
        RETIRED.with(|retired| retired.replace(Some(delegate)));
    }
}

/// The open dialog. The system copies the picked file into the app's temporary
/// folder (`asCopy`), so the path answered is readable without security-scoped
/// access.
fn open(mtm: MainThreadMarker, options: &OpenOptions, sender: Sender<PathBuf>) {
    let mut types: Vec<Retained<UTType>> = picker_types(&options.filters)
        .iter()
        .filter_map(content_type)
        .collect();
    if types.is_empty() {
        // No filter, or none the system knows: any file.
        types.extend(UTType::typeWithIdentifier(&NSString::from_str(
            "public.item",
        )));
    }
    let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
        mtm.alloc(),
        &NSArray::from_retained_slice(&types),
        true,
    );
    show_picker(
        mtm,
        &picker,
        options.title.as_deref(),
        options.start_folder.as_deref(),
        sender,
    );
}

/// The export dialog. `asCopy` leaves the app its own file.
fn export(mtm: MainThreadMarker, options: &ExportOptions, sender: Sender<PathBuf>) {
    let url = NSURL::fileURLWithPath_isDirectory(
        &NSString::from_str(&options.file.to_string_lossy()),
        false,
    );
    let picker = UIDocumentPickerViewController::initForExportingURLs_asCopy(
        mtm.alloc(),
        &NSArray::from_retained_slice(&[url]),
        true,
    );
    show_picker(
        mtm,
        &picker,
        options.title.as_deref(),
        options.start_folder.as_deref(),
        sender,
    );
}

/// Presents a document picker that completes `sender`.
fn show_picker(
    mtm: MainThreadMarker,
    picker: &Retained<UIDocumentPickerViewController>,
    title: Option<&str>,
    start_folder: Option<&Path>,
    sender: Sender<PathBuf>,
) {
    if let Some(folder) = start_folder {
        let url = NSURL::fileURLWithPath_isDirectory(
            &NSString::from_str(&folder.to_string_lossy()),
            true,
        );
        picker.setDirectoryURL(Some(&url));
    }
    if let Some(title) = title {
        picker.setTitle(Some(&NSString::from_str(title)));
    }
    let delegate = PickerDelegate::new(mtm);
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    if !present(mtm, picker) {
        return;
    }
    // On iPad a picker that shows may have no presenter yet: do not drop it here.
    let unsure = picker.presentingViewController().is_none();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let pending = Pending {
        id,
        picker: Weak::from_retained(picker),
        delegate,
        sender,
    };
    PICKERS.with(|pickers| pickers.borrow_mut().push(pending));
    if unsure {
        cancel_unless_shown(id);
    }
}

/// Answers the picker `id` with nothing if it is not on screen after [`APPEAR_TIMEOUT`].
fn cancel_unless_shown(id: u64) {
    let Ok(when) = DispatchTime::try_from(APPEAR_TIMEOUT) else {
        return;
    };
    let _ = DispatchQueue::main().after(when, move || {
        let refused = PICKERS.with(|pickers| {
            take_hidden(
                &mut pickers.borrow_mut(),
                |pending| pending.id == id,
                |pending| {
                    pending
                        .picker
                        .load()
                        .is_some_and(|picker| is_on_screen(&picker))
                },
            )
        });
        drop(refused);
    });
}

fn is_on_screen(controller: &UIViewController) -> bool {
    controller.presentingViewController().is_some()
        || controller
            .viewIfLoaded()
            .is_some_and(|view| view.window().is_some())
}
