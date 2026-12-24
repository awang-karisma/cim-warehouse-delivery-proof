//! The main window's pages, their order in the sidebar and their shortcuts.

use gpui_kit::{Action, KeyBinding};

gpui_kit::actions!(
    main_window,
    [
        /// Ctrl+1: Perlu Perhatian.
        ShowAttention,
        /// Ctrl+2: Foto Masuk.
        ShowPhotoIntake,
        /// Ctrl+3: Pengiriman.
        ShowDeliveries,
        /// Ctrl+4: Penerimaan Barang.
        ShowSupplierReceipts,
    ]
);

/// The key context the page shortcuts work in: the whole main window.
pub(super) const KEY_CONTEXT: &str = "MainWindow";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Attention,
    PhotoIntake,
    Deliveries,
    SupplierReceipts,
    Settings,
}

impl Page {
    /// The sidebar's pages, top to bottom, in the order staff work in.
    /// Pengaturan is not among them: it sits in the sidebar footer.
    pub const SIDEBAR: [Self; 4] = [
        Self::Attention,
        Self::PhotoIntake,
        Self::Deliveries,
        Self::SupplierReceipts,
    ];

    /// Every page, for per-page state such as scroll positions.
    pub const ALL: [Self; 5] = [
        Self::Attention,
        Self::PhotoIntake,
        Self::Deliveries,
        Self::SupplierReceipts,
        Self::Settings,
    ];

    /// The page the window opens on: the day's work starts with new photos.
    pub const START: Self = Self::PhotoIntake;

    /// The catalog key of the page's name in the sidebar.
    pub fn key(self) -> &'static str {
        match self {
            Self::Attention => "page-attention",
            Self::PhotoIntake => "page-photo-intake",
            Self::Deliveries => "page-deliveries",
            Self::SupplierReceipts => "page-supplier-receipts",
            Self::Settings => "page-settings",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|page| *page == self)
            .expect("every page is in ALL")
    }

    /// Ctrl+1–4 follow the sidebar from the top; Pengaturan has no shortcut.
    pub fn shortcut(self) -> Option<&'static str> {
        const SHORTCUTS: [&str; Page::SIDEBAR.len()] = ["ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4"];
        Self::SIDEBAR
            .iter()
            .position(|page| *page == self)
            .map(|index| SHORTCUTS[index])
    }

    fn action(self) -> Option<Box<dyn Action>> {
        Some(match self {
            Self::Attention => Box::new(ShowAttention),
            Self::PhotoIntake => Box::new(ShowPhotoIntake),
            Self::Deliveries => Box::new(ShowDeliveries),
            Self::SupplierReceipts => Box::new(ShowSupplierReceipts),
            Self::Settings => return None,
        })
    }

    fn key_binding(self) -> Option<KeyBinding> {
        let shortcut = self.shortcut()?;
        let context = Some(KEY_CONTEXT);
        Some(match self {
            Self::Attention => KeyBinding::new(shortcut, ShowAttention, context),
            Self::PhotoIntake => KeyBinding::new(shortcut, ShowPhotoIntake, context),
            Self::Deliveries => KeyBinding::new(shortcut, ShowDeliveries, context),
            Self::SupplierReceipts => KeyBinding::new(shortcut, ShowSupplierReceipts, context),
            Self::Settings => return None,
        })
    }

    /// The page an action shows.
    pub fn for_action(action: &dyn Action) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|page| page.action().is_some_and(|own| own.partial_eq(action)))
    }
}

/// Ctrl+1–4, bound in the main window.
pub(super) fn key_bindings() -> Vec<KeyBinding> {
    Page::SIDEBAR
        .into_iter()
        .filter_map(Page::key_binding)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_lists_the_pages_in_work_order_with_settings_apart() {
        assert_eq!(
            Page::SIDEBAR,
            [
                Page::Attention,
                Page::PhotoIntake,
                Page::Deliveries,
                Page::SupplierReceipts
            ]
        );
        assert!(!Page::SIDEBAR.contains(&Page::Settings));
        assert_eq!(Page::START, Page::PhotoIntake);
    }

    #[test]
    fn ctrl_1_to_4_follow_the_sidebar() {
        let shortcuts: Vec<_> = Page::ALL.map(Page::shortcut).into();
        assert_eq!(
            shortcuts,
            [
                Some("ctrl-1"),
                Some("ctrl-2"),
                Some("ctrl-3"),
                Some("ctrl-4"),
                None
            ]
        );
    }

    #[test]
    fn each_shortcut_action_shows_its_page() {
        assert_eq!(Page::for_action(&ShowAttention), Some(Page::Attention));
        assert_eq!(Page::for_action(&ShowPhotoIntake), Some(Page::PhotoIntake));
        assert_eq!(Page::for_action(&ShowDeliveries), Some(Page::Deliveries));
        assert_eq!(
            Page::for_action(&ShowSupplierReceipts),
            Some(Page::SupplierReceipts)
        );
    }

    #[test]
    fn every_sidebar_shortcut_is_bound() {
        let bindings = key_bindings();
        assert_eq!(bindings.len(), Page::SIDEBAR.len());
        for (binding, page) in bindings.iter().zip(Page::SIDEBAR) {
            assert_eq!(Page::for_action(binding.action()), Some(page));
        }
    }

    #[test]
    fn page_names_are_distinct_keys() {
        let mut keys: Vec<_> = Page::ALL.map(Page::key).into();
        keys.dedup();
        assert_eq!(keys.len(), Page::ALL.len());
        assert_eq!(Page::ALL.map(Page::index), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn every_page_is_named_in_both_catalogs() {
        use crate::i18n::{Language, Translator};
        for language in Language::ALL {
            let translator = Translator::new(language);
            for page in Page::ALL {
                assert_ne!(translator.t(page.key()), page.key(), "{language:?}");
            }
        }
        assert_eq!(
            Page::SIDEBAR.map(|page| Translator::new(Language::Indonesian).t(page.key())),
            [
                "Perlu Perhatian",
                "Foto Masuk",
                "Pengiriman",
                "Penerimaan Barang"
            ]
        );
    }
}
