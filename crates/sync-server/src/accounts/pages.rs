//! The account pages: askama templates with plain forms, no inline script.

use askama::Template;

/// What the pages say while the server can't send mail to anyone.
pub const MAIL_DOWN: &str =
    "We can't send email right now. Try again later. Noura works without an account.";

#[derive(Template)]
#[template(path = "sign_in.html")]
pub struct SignIn {
    /// [`MAIL_DOWN`] while mail is down, or empty.
    pub mail_notice: &'static str,
}

#[derive(Template)]
#[template(path = "sign_up.html")]
pub struct SignUp<'a> {
    pub terms_url: &'a str,
    pub privacy_url: &'a str,
    /// [`MAIL_DOWN`] while mail is down, or empty.
    pub mail_notice: &'static str,
}

/// The answer to every address that asks for a link. It can't promise a
/// link, because saying who gets none would tell who has an account.
#[derive(Template)]
#[template(path = "check_email.html")]
pub struct CheckEmail<'a> {
    pub email: &'a str,
    /// Where to write for help, or empty.
    pub support_email: &'a str,
    /// [`MAIL_DOWN`] while mail is down, or empty.
    pub mail_notice: &'static str,
}

/// [`CheckEmail`] as plain text, for the passkey sign-up's status line.
#[derive(Template)]
#[template(path = "check_email.txt")]
pub struct CheckEmailText<'a> {
    pub email: &'a str,
    /// Where to write for help, or empty.
    pub support_email: &'a str,
    /// [`MAIL_DOWN`] while mail is down, or empty.
    pub mail_notice: &'static str,
}

/// The page a mailed link opens: one button that posts the link's token,
/// so a mail scanner that fetches the link uses nothing.
#[derive(Template)]
#[template(path = "continue.html")]
pub struct Continue<'a> {
    pub heading: &'a str,
    pub action: &'a str,
    pub token: &'a str,
    pub button: &'a str,
}

#[derive(Template)]
#[template(path = "account.html")]
pub struct Account<'a> {
    pub lang: &'a str,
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

/// The step between the payment provider and an account page. It works as
/// [`Upgrade`] does, and shows the same to everyone.
#[derive(Template)]
#[template(path = "back.html")]
pub struct Back<'a> {
    pub lang: &'a str,
    pub next: &'static str,
    pub heading: &'a str,
    pub button: &'a str,
}

/// The page after a checkout: the plan once it's active, or else the wait
/// for the provider's message.
#[derive(Template)]
#[template(path = "subscribed.html")]
pub struct Subscribed<'a> {
    pub lang: &'a str,
    pub heading: &'a str,
    /// The active plan's name, or empty while the message is on its way.
    pub plan_name: &'a str,
    /// The number of the check that follows by itself, if one does.
    pub next_check: Option<u8>,
    /// How many seconds until that check.
    pub seconds: u8,
    pub text: &'a str,
    pub check_label: &'a str,
    pub account_label: &'a str,
    /// What leads to the support address once the checks ran out.
    pub help: &'a str,
    pub support_email: &'a str,
}

/// A question before a change to the plan: its lines, then one button per
/// choice, each posting `when` to `action`.
#[derive(Template)]
#[template(path = "confirm.html")]
pub struct Confirm<'a> {
    pub lang: &'a str,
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
    pub heading: &'a str,
    pub text: &'a str,
}

/// The device page (§7): where a signed-in person enters the user code
/// that the desktop app shows.
#[derive(Template)]
#[template(path = "device.html")]
pub struct Device<'a> {
    pub error: &'a str,
}

/// The device page before you sign in.
#[derive(Template)]
#[template(path = "device_sign_in.html")]
pub struct DeviceSignIn;

/// The device page's confirmation: the code again, with approve and deny.
#[derive(Template)]
#[template(path = "device_confirm.html")]
pub struct DeviceConfirm<'a> {
    pub email: &'a str,
    pub code: &'a str,
    pub expires: u64,
    pub confirmation: &'a str,
}

/// The invitation page (§11): it tells a browser visitor to open the link
/// in Noura, and loads no script, so nothing on it reads the fragment that
/// holds the invitation's secret.
#[derive(Template)]
#[template(path = "invite.html")]
pub struct Invite<'a> {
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
