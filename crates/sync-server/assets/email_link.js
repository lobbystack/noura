// Posts the form on a mailed link's page, once and only while someone sees
// the page. Fetching the page doesn't use the link up, so a mail scanner or a
// link preview leaves it working. Without this script the form shows its
// button after 3 seconds.
const form = document.querySelector("form");
let sent = false;

function send() {
  if (sent) return;
  const seen = document.visibilityState === "visible" && !document.prerendering;
  // The button's 3 seconds start when the page shows.
  form.hidden = !seen;
  if (!seen) return;
  // The page's history entry remembers the post through Back and a reload.
  if (history.state === "sent") {
    location.replace("/account");
    return;
  }
  sent = true;
  history.replaceState("sent", "");
  form.requestSubmit();
  // Safari stops the button's animation while it waits for the answer.
  setTimeout(() => { form.style.visibility = "visible"; }, 3000);
}

send();
document.addEventListener("visibilitychange", send);
document.addEventListener("prerenderingchange", send);
// Back can also show the page as it was, without running it again.
addEventListener("pageshow", (event) => {
  if (event.persisted && sent) location.replace("/account");
});
