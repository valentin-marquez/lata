//! Links from outside lata, like `lata://install-mod?id=<id>` and
//! `lata://install-collection?id=<id>`, which the browser extension opens from a Workshop page,
//! and `lata://install-pack?url=<https address>`, for a `.lata` pack someone shares. Any web
//! page can open one, so nothing here trusts what it says: it is read strictly, the item is
//! checked against Steam (or the pack read like any other), and the user always confirms.

#[path = "browser.model.rs"]
pub mod browser;
#[path = "install.view.rs"]
pub mod install;
#[path = "protocol.model.rs"]
pub mod protocol;
#[path = "single.model.rs"]
pub mod single;

use steam::reqwest::Url;

use crate::instance::Instance;
use crate::instance::mods::{self, Bundle, Listing};
use crate::pack::fetch::{self, Fetched};

const SCHEME: &str = "lata://";
/// The longest Workshop link read; a real one is about 40 characters.
const MAX_LEN: usize = 200;
/// The longest pack link read: its address goes inside, with its symbols spelled out.
const MAX_PACK: usize = 3 * fetch::MAX_URL;
const NOT_OURS: &str = n!("that isn't a lata link");

/// What reaches the running lata from outside: a link, or a second lata asking it to show itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// The text of a link, not yet read (`parse` decides).
    Link(String),
    Show,
    /// From the tray's menu: quit lata, even with its window hidden.
    #[cfg_attr(
        not(any(windows, target_os = "linux", target_os = "macos")),
        expect(dead_code, reason = "only the Windows, macOS and Linux trays send it")
    )]
    Quit,
}

/// What a link asks for.
#[derive(Debug, PartialEq)]
pub enum Request {
    /// Install the Workshop item with this id.
    InstallMod(u64),
    /// Install the mods of the Workshop collection with this id.
    InstallCollection(u64),
    /// Open the pack at this address.
    OpenPack(Url),
}

/// What a link points at, as the Workshop lists it, for the dialog that asks the user.
#[derive(Debug, Clone)]
pub enum Found {
    Mod(Listing),
    Collection(Bundle),
}

impl Found {
    /// Its Workshop id.
    pub fn id(&self) -> u64 {
        match self {
            Found::Mod(found) => found.item.id,
            Found::Collection(found) => found.id,
        }
    }
}

/// What a link offers, once looked up, for the dialog that asks the user.
#[derive(Debug, Clone)]
pub enum Offer {
    Workshop(Found),
    Pack(Fetched),
}

impl Offer {
    /// What tells it from the others waiting their turn: the Workshop id, or the pack's address.
    pub fn id(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        match self {
            Offer::Workshop(found) => found.id(),
            Offer::Pack(found) => {
                let mut hasher = DefaultHasher::new();
                found.url.hash(&mut hasher);
                hasher.finish()
            }
        }
    }

    /// Lets go of what it brought when nobody will be asked about it.
    pub fn discard(&self) {
        if let Offer::Pack(found) = self {
            found.discard();
        }
    }
}

/// The links among the arguments lata was started with. The system hands over the link it was
/// asked to open, maybe next to other arguments; this keeps only what claims to be one of ours
/// (`parse` still decides whether it is valid).
pub fn from_args(args: impl IntoIterator<Item = String>) -> Vec<String> {
    args.into_iter()
        .filter(|arg| {
            arg.get(..SCHEME.len() - 2)
                .is_some_and(|start| start.eq_ignore_ascii_case("lata:"))
        })
        .collect()
}

/// Reads a link. Only `lata://install-mod` and `lata://install-collection` with exactly one
/// `id=` made of digits, and `lata://install-pack` with exactly one `url=` that
/// [`fetch::address`] takes, are accepted; other parameters are ignored, and anything else is
/// refused with a reason.
pub fn parse(text: &str) -> Result<Request, &'static str> {
    let text = text.trim();
    if text.len() > MAX_PACK || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(crate::i18n::tr(NOT_OURS));
    }
    let rest = text
        .get(..SCHEME.len())
        .filter(|start| start.eq_ignore_ascii_case(SCHEME))
        .map(|_| &text[SCHEME.len()..])
        .ok_or(crate::i18n::tr(NOT_OURS))?;
    // Some systems add a slash at the end, and a fragment never matters.
    let rest = rest.split('#').next().unwrap_or("").trim_end_matches('/');
    let (action, query) = rest.split_once('?').unwrap_or((rest, ""));
    let action = action.trim_end_matches('/');
    if action.eq_ignore_ascii_case("install-pack") {
        // `Url` undoes the spelling-out (`%3A` for `:`) the address needs to travel in a link.
        let query =
            Url::parse(&format!("https://lata/?{query}")).map_err(|_| crate::i18n::tr(NOT_OURS))?;
        let mut urls = query.query_pairs().filter(|(name, _)| name == "url");
        let (Some((_, url)), None) = (urls.next(), urls.next()) else {
            return Err(t!("the link needs exactly one pack address"));
        };
        return fetch::address(&url).map(Request::OpenPack);
    }
    if text.len() > MAX_LEN {
        return Err(crate::i18n::tr(NOT_OURS));
    }
    let request: fn(u64) -> Request = if action.eq_ignore_ascii_case("install-mod") {
        Request::InstallMod
    } else if action.eq_ignore_ascii_case("install-collection") {
        Request::InstallCollection
    } else {
        return Err(t!("lata doesn't know that link"));
    };
    let mut ids = query.split('&').filter_map(|pair| pair.strip_prefix("id="));
    let (Some(id), None) = (ids.next(), ids.next()) else {
        return Err(t!("the link needs exactly one Workshop id"));
    };
    if id.is_empty() || id.len() > 20 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(t!("the Workshop id isn't a number"));
    }
    id.parse()
        .ok()
        .filter(|id| *id != 0)
        .map(request)
        .ok_or(t!("the Workshop id isn't valid"))
}

/// What was pasted into lata, as a link: a pack's own `https` address becomes the link that
/// opens it, and anything else stays as it is for [`parse`] to judge.
pub fn pasted(text: &str) -> String {
    let text = text.trim();
    let address = text
        .get(..8)
        .is_some_and(|start| start.eq_ignore_ascii_case("https://"));
    match address {
        true => Url::parse_with_params("lata://install-pack", [("url", text)])
            .map(String::from)
            .unwrap_or_default(),
        false => text.to_owned(),
    }
}

/// What a link asks to install, as the Workshop lists it or as the pack's own index says, for
/// the dialog that asks the user. The link's word for it must be true, whatever else it says:
/// a mod link needs a Project Zomboid mod (not a collection, a guide, an illustration or
/// another game's item), a collection link needs a collection with Project Zomboid mods in
/// it, and a pack link needs a pack lata can open.
pub async fn resolve(text: &str) -> Result<Offer, String> {
    let found = match parse(text)? {
        Request::OpenPack(url) => return fetch::fetch(url).await.map(Offer::Pack),
        Request::InstallMod(id) => {
            let listing = mods::lookup(id).await?;
            if !listing.item.is_mod() {
                return Err(t!("that Workshop item isn't a mod (it may be a guide or art)").into());
            }
            Found::Mod(listing)
        }
        Request::InstallCollection(id) => {
            let bundle = mods::collection(id).await?;
            // Of either build line: which ones fit is decided once the instance is known.
            let (modern, legacy) = bundle.split(true);
            if modern.is_empty() && legacy.is_empty() {
                return Err(t!("that collection has no Project Zomboid mods").into());
            }
            Found::Collection(bundle)
        }
    };
    Ok(Offer::Workshop(found))
}

/// The instance to have selected in the install dialog: the one a mod went into last, if it
/// still exists; else the only instance there is; else none, so the first time the user chooses.
pub fn preselect(instances: &[Instance], remembered: Option<&str>) -> Option<usize> {
    remembered
        .and_then(|id| instances.iter().position(|i| i.id == id))
        .or((instances.len() == 1).then_some(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u64) -> Result<Request, &'static str> {
        Ok(Request::InstallMod(n))
    }

    #[test]
    fn reads_an_install_link() {
        assert_eq!(parse("lata://install-mod?id=3832274571"), id(3832274571));
        // A collection has its own word, read the same way.
        for link in [
            "lata://install-collection?id=3834236342",
            "LATA://Install-Collection/?id=3834236342#top",
        ] {
            assert_eq!(
                parse(link),
                Ok(Request::InstallCollection(3834236342)),
                "{link}"
            );
        }
        // How browsers and systems tend to hand it over.
        for link in [
            "  lata://install-mod?id=42\n",
            "LATA://Install-Mod?id=42",
            "lata://install-mod/?id=42",
            "lata://install-mod?id=42/",
            "lata://install-mod?id=42#top",
            "lata://install-mod?from=steam&id=42&v=2",
        ] {
            assert_eq!(parse(link), id(42), "{link}");
        }
    }

    #[test]
    fn reads_a_pack_link() {
        let address = "https://github.com/someone/packs/releases/download/v2/friends.lata?a=1&b=2";
        let pack = |link: &str| match parse(link) {
            Ok(Request::OpenPack(url)) => Some(url.to_string()),
            _ => None,
        };
        // The address travels spelled out, so its own `&` and `?` aren't taken for the link's.
        let link = "lata://install-pack?url=https%3A%2F%2Fgithub.com%2Fsomeone%2Fpacks%2Freleases%2Fdownload%2Fv2%2Ffriends.lata%3Fa%3D1%26b%3D2";
        assert_eq!(pack(link).as_deref(), Some(address));
        assert_eq!(
            pack("LATA://Install-Pack/?from=site&url=https%3A%2F%2Flata.example%2Fp.lata")
                .as_deref(),
            Some("https://lata.example/p.lata")
        );
        // A pasted address becomes that same link; a pasted link stays as it is.
        assert_eq!(pasted(&format!("  {address}\n")), link);
        assert_eq!(pasted(link), link);
        assert_eq!(
            pasted("lata://install-mod?id=42"),
            "lata://install-mod?id=42"
        );
        for bad in [
            "lata://install-pack",
            "lata://install-pack?url=",
            "lata://install-pack?url=http%3A%2F%2Fgithub.com%2Fp.lata",
            "lata://install-pack?url=file%3A%2F%2F%2Fhome%2Fme%2Fp.lata",
            "lata://install-pack?url=https%3A%2F%2F192.168.1.1%2Fp.lata",
            "lata://install-pack?url=https%3A%2F%2Fa.example%2Fp.lata&url=https%3A%2F%2Fb.example%2Fp.lata",
            "lata://install-pack?url=https%3A%2F%2Fa.example%2Fmy+pack.lata",
            "lata://install-pack?id=42",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let long = format!(
            "lata://install-pack?url=https%3A%2F%2Fa.example%2F{}",
            "x".repeat(MAX_PACK)
        );
        assert!(parse(&long).is_err());
    }

    #[test]
    fn keeps_only_the_links_among_the_arguments() {
        fn args(list: &[&str]) -> Vec<String> {
            list.iter().map(|a| a.to_string()).collect()
        }
        assert_eq!(
            from_args(args(&[
                "lata://install-mod?id=1",
                "--debug",
                "LATA:install-mod?id=2"
            ])),
            ["lata://install-mod?id=1", "LATA:install-mod?id=2"]
        );
        assert!(from_args(args(&[])).is_empty());
        // Not links, and not a character boundary where the scheme would end.
        assert!(from_args(args(&["--lata", "https://lata.example", "lul", "ñññ"])).is_empty());
    }

    #[test]
    fn refuses_what_is_not_a_clean_install_link() {
        for link in [
            "",
            "lata://",
            "lata://install-mod",
            "lata://install-mod?id=",
            "lata://install-mod?id=0",
            "lata://install-mod?id=-1",
            "lata://install-mod?id=12ab",
            "lata://install-mod?id=%31%32",
            "lata://install-mod?id=1.5",
            "lata://install-mod?id=18446744073709551616",
            "lata://install-mod?id=000000000000000000001",
            "lata://install-mod?id=1&id=2",
            "lata://install-mod?ID=1",
            "lata://delete-everything?id=1",
            "lata://install-collection",
            "lata://install-collection?id=abc",
            "lata://install-collections?id=1",
            "lata://install-mod/extra?id=1",
            "lata:/install-mod?id=1",
            "lata:install-mod?id=1",
            "xlata://install-mod?id=1",
            "https://steamcommunity.com/sharedfiles/filedetails/?id=1",
            "lata://install-mod?id=1 2",
            "lata://install-mod?id=1\u{0}",
            "lata://install-mod?id=1\r\nlata://install-mod?id=2",
            "lata://install-mod?id=\u{661}",
        ] {
            assert!(parse(link).is_err(), "{link:?}");
        }
        let long = format!("lata://install-mod?id=1&pad={}", "x".repeat(300));
        assert!(parse(&long).is_err(), "a link that long is not ours");
    }

    fn instance(id: &str) -> Instance {
        Instance {
            id: id.into(),
            dir: std::path::PathBuf::new(),
            name: id.into(),
            branch: "public".into(),
            build: None,
            last_played: None,
            icon: None,
            memory_gb: None,
            jvm_args: String::new(),
            launch_args: String::new(),
        }
    }

    #[test]
    fn preselects_the_last_instance_when_it_still_exists() {
        let two = [instance("a"), instance("b")];
        assert_eq!(preselect(&two, Some("b")), Some(1));
        // First time, or the remembered one is gone: with several, the user chooses.
        assert_eq!(preselect(&two, None), None);
        assert_eq!(preselect(&two, Some("deleted")), None);
        // With only one there is nothing to choose.
        let one = [instance("a")];
        assert_eq!(preselect(&one, None), Some(0));
        assert_eq!(preselect(&one, Some("deleted")), Some(0));
        assert_eq!(preselect(&[], Some("a")), None);
    }

    /// Against Steam: a mod resolves; a guide of the same game, a collection and a made-up id
    /// don't. It downloads the mod's picture into lata's cache, so point `LATA_HOME` at a
    /// scratch folder: `LATA_HOME=/tmp/x cargo test -p lata -- --ignored link`.
    #[test]
    #[ignore = "needs network access to Steam"]
    fn resolves_only_a_mod_with_files() {
        let run = |link: String| {
            tokio::runtime::Runtime::new()
                .expect("a runtime")
                .block_on(async move { resolve(&link).await })
        };
        let Offer::Workshop(Found::Mod(listing)) =
            run("lata://install-mod?id=3832274571".into()).expect("a PZ mod")
        else {
            panic!("a mod link resolves to a mod");
        };
        assert_eq!(listing.item.id, 3832274571);
        assert!(!listing.item.title.is_empty());

        // A collection resolves only through its own link, and a mod isn't one.
        let Offer::Workshop(Found::Collection(bundle)) =
            run("lata://install-collection?id=3834236342".into()).expect("a PZ collection")
        else {
            panic!("a collection link resolves to a collection");
        };
        assert_eq!(bundle.id, 3834236342);
        assert!(!bundle.mods.is_empty());
        assert!(run("lata://install-collection?id=3832274571".into()).is_err());

        // The Workshop's "Modding Policy" guide: a Project Zomboid item, but not a mod.
        let guide = run("lata://install-mod?id=2872282653".into()).unwrap_err();
        assert!(guide.contains("isn't a mod"), "{guide}");
        // A collection of PZ mods, and an id nobody has.
        assert!(run("lata://install-mod?id=3834236342".into()).is_err());
        assert!(run("lata://install-mod?id=1".into()).is_err());
        // A link that isn't ours never gets to Steam.
        assert_eq!(
            run("lata://nope".into()).unwrap_err(),
            "lata doesn't know that link"
        );
    }
}
