//! The account pages: askama templates with plain forms, no inline script.

use askama::Template;

use super::lang::Lang;

/// What the pages say while the server can't send mail to anyone.
pub fn mail_down(lang: Lang) -> &'static str {
    lang.pick(
        "We can't send email right now. Try again later. Noura works without an account.",
        "Nous ne pouvons pas envoyer de courriel pour le moment. Réessayez plus tard. Noura fonctionne sans compte.",
        "No podemos enviar correos en este momento. Inténtalo más tarde. Noura funciona sin cuenta.",
    )
}

/// What the passkey sign-up's form says to every address, unless mail is
/// down.
pub fn confirm_email(lang: Lang) -> &'static str {
    lang.pick(
        "Check your email for the link that confirms your address.",
        "Vérifiez vos courriels pour le lien qui confirme votre adresse.",
        "Revisa tu correo para encontrar el enlace que confirma tu dirección.",
    )
}

/// The accessible label for the language switcher in `lang`.
pub fn lang_nav_label(lang: Lang) -> &'static str {
    lang.pick("Language", "Langue", "Idioma")
}

/// The "Back to sign in" link text in `lang`.
pub fn back_to_sign_in(lang: Lang) -> &'static str {
    lang.pick(
        "Back to sign in",
        "Retour à la connexion",
        "Volver a iniciar sesión",
    )
}

#[derive(Template)]
#[template(path = "sign_in.html")]
pub struct SignIn<'a> {
    pub lang: &'a str,
    pub lang_nav_label: &'a str,
    pub lang_back: &'a str,
    pub title: &'a str,
    pub heading: &'a str,
    pub passkey_button: &'a str,
    pub or_label: &'a str,
    pub email_label: &'a str,
    pub submit_button: &'a str,
    pub aside_prompt: &'a str,
    pub create_account_link: &'a str,
    /// [`mail_down`] while mail is down, or empty.
    pub mail_notice: &'static str,
}

#[derive(Template)]
#[template(path = "sign_up.html")]
pub struct SignUp<'a> {
    pub lang: &'a str,
    pub lang_nav_label: &'a str,
    pub lang_back: &'a str,
    pub title: &'a str,
    pub heading: &'a str,
    pub email_label: &'a str,
    pub terms_prefix: &'a str,
    pub terms_url: &'a str,
    pub terms_label: &'a str,
    pub terms_and: &'a str,
    pub privacy_url: &'a str,
    pub privacy_label: &'a str,
    pub terms_suffix: &'a str,
    pub passkey_button: &'a str,
    pub submit_button: &'a str,
    pub aside_prompt: &'a str,
    pub sign_in_link: &'a str,
    /// [`mail_down`] while mail is down, or empty.
    pub mail_notice: &'static str,
}

/// The answer to every address that asks for a link, also one that gets
/// none, because saying so would tell who has an account.
#[derive(Template)]
#[template(path = "check_email.html")]
pub struct CheckEmail<'a> {
    pub lang: &'a str,
    pub lang_nav_label: &'a str,
    pub lang_back: &'a str,
    pub heading: &'a str,
    pub body_before: &'a str,
    pub email: &'a str,
    pub body_after: &'a str,
    pub mail_down_heading: &'a str,
    pub mail_down_body: &'a str,
    pub back_label: &'a str,
    /// [`mail_down`] while mail is down, or empty.
    pub mail_notice: &'static str,
}

/// The page a sign-in link opens: an empty one whose script posts the link's
/// token, so a mail scanner that fetches the link uses nothing.
#[derive(Template)]
#[template(path = "email_link.html")]
pub struct EmailLink<'a> {
    pub lang: &'a str,
    pub token: &'a str,
    pub button: &'a str,
}

/// The page of a mailed link that waits for a person: one button that posts
/// the link's token.
#[derive(Template)]
#[template(path = "continue.html")]
pub struct Continue<'a> {
    pub lang: &'a str,
    pub heading: &'a str,
    pub action: &'a str,
    pub token: &'a str,
    pub button: &'a str,
    /// The email whose account takes the place of the signed-in one, or
    /// empty.
    pub switch_to: &'a str,
}

#[derive(Template)]
#[template(path = "account.html")]
pub struct Account<'a> {
    pub lang: &'a str,
    pub lang_back: &'a str,
    pub title: &'a str,
    pub account_nav_label: &'a str,
    pub billing_nav_label: &'a str,
    pub back_to_site_label: &'a str,
    pub email_label: &'a str,
    pub email: &'a str,
    pub passkeys_label: &'a str,
    pub passkeys: usize,
    pub passkeys_line: &'a str,
    pub add_passkey: &'a str,
    pub devices_label: &'a str,
    pub devices_desc: &'a str,
    pub device_link: &'a str,
    pub support_label: &'a str,
    pub support_email: &'a str,
    pub email_us_label: &'a str,
    pub sign_out: &'a str,
    pub lang_nav_label: &'a str,
    /// Whether the server sells plans, which shows the plan section.
    pub billing: bool,
    pub plan_heading: &'a str,
    pub plan_id: &'a str,
    pub plan_name: &'a str,
    pub usage: &'a str,
    /// A line about the subscription, such as a failed payment, or empty.
    pub notice: &'a str,
    /// The line about workspaces over plan, or empty.
    pub over_plan: &'a str,
    /// What a visit after a payment says while no plan is active.
    pub unconfirmed: Option<super::plan::Unconfirmed>,
    /// The plans to upgrade to, rendered as pricing cards.
    pub offers: &'a [super::plan::Offer],
    pub has_both_periods: bool,
    pub yearly_label: &'a str,
    pub yearly_save: &'a str,
    pub monthly_label: &'a str,
    pub currency_code: &'a str,
    pub manage: bool,
    pub manage_label: &'a str,
    pub cancel: bool,
    pub cancel_label: &'a str,
    pub withdraw: bool,
    pub withdraw_label: &'a str,
    pub refund: bool,
    pub refund_label: &'a str,
}

/// The step between a link from elsewhere and the checkout: a refresh from
/// this page, a navigation within the server's own site, sends the web
/// session's strict cookie that the link's navigation didn't.
#[derive(Template)]
#[template(path = "upgrade.html")]
pub struct Upgrade<'a> {
    pub lang: &'a str,
    pub plan: &'a str,
    pub heading: &'a str,
    pub button: &'a str,
}

/// The step between the payment provider and the account page. It works as
/// [`Upgrade`] does, and shows the same to everyone: nothing, and a link
/// once the browser should have gone on.
#[derive(Template)]
#[template(path = "back.html")]
pub struct Back<'a> {
    pub lang: &'a str,
    pub next: &'static str,
    /// Whether the next page may take the server
    /// [`PLAN_WAIT`](super::plan::PLAN_WAIT), so the link comes after that.
    pub waits: bool,
    pub button: &'a str,
}

/// A question before a change to the plan: its lines, then one button per
/// choice, each posting `when` to `action`.
#[derive(Template)]
#[template(path = "confirm.html")]
pub struct Confirm<'a> {
    pub lang: &'a str,
    pub lang_back: &'a str,
    pub heading: &'a str,
    pub lines: &'a [String],
    pub action: &'a str,
    pub choices: &'a [(&'a str, String)],
    pub back: &'a str,
    pub lang_nav_label: &'a str,
}

/// What a change to the plan did, in the account's language.
#[derive(Template)]
#[template(path = "notice.html")]
pub struct Notice<'a> {
    pub lang: &'a str,
    pub heading: &'a str,
    pub text: &'a str,
    pub back: &'a str,
}

#[derive(Template)]
#[template(path = "message.html")]
pub struct Message<'a> {
    pub lang: &'a str,
    pub lang_nav_label: &'a str,
    pub lang_back: &'a str,
    pub heading: &'a str,
    pub text: &'a str,
    pub back_label: &'a str,
}

/// The device page (§7): where a signed-in person enters the user code
/// that the desktop app shows.
#[derive(Template)]
#[template(path = "device.html")]
pub struct Device<'a> {
    pub lang: &'a str,
    pub lang_nav_label: &'a str,
    pub lang_back: &'a str,
    pub title: &'a str,
    pub heading: &'a str,
    pub body: &'a str,
    pub code_label: &'a str,
    pub submit_button: &'a str,
    pub error: &'a str,
}

/// The device page before you sign in.
#[derive(Template)]
#[template(path = "device_sign_in.html")]
pub struct DeviceSignIn<'a> {
    pub lang: &'a str,
    pub lang_nav_label: &'a str,
    pub lang_back: &'a str,
    pub title: &'a str,
    pub heading: &'a str,
    pub body: &'a str,
    pub sign_in_link: &'a str,
}

/// The device page's confirmation: the code again, with approve and deny.
#[derive(Template)]
#[template(path = "device_confirm.html")]
pub struct DeviceConfirm<'a> {
    pub lang: &'a str,
    pub lang_nav_label: &'a str,
    pub lang_back: &'a str,
    pub title: &'a str,
    pub heading: &'a str,
    pub prompt: String,
    pub code: &'a str,
    pub warning: &'a str,
    pub expires: u64,
    pub confirmation: &'a str,
    pub approve_button: &'a str,
    pub deny_button: &'a str,
}

/// The invitation page (§11): it tells a browser visitor to open the link
/// in Noura, and loads no script, so nothing on it reads the fragment that
/// holds the invitation's secret.
#[derive(Template)]
#[template(path = "invite.html")]
pub struct Invite<'a> {
    pub lang: &'a str,
    pub lang_nav_label: &'a str,
    pub lang_back: &'a str,
    pub heading: &'a str,
    pub text: &'a str,
}

/// The share viewer (§24): account-web fetches the snapshot, verifies and
/// decrypts it with the keys in the fragment and fills the page.
#[derive(Template)]
#[template(path = "share.html")]
pub struct Share {
    /// The link's token hash in hex, which names the link in a report. The
    /// server lists and revokes links by it, and it opens nothing.
    pub id: String,
}
