// Loads account-web, the WebAssembly module that runs passkey ceremonies.
// The pages work as plain forms without it.
import init from "./account_web.js";

init();

// Progressive enhancement for the pure-CSS <details> language switcher:
// close on outside click or Escape.
const closeSwitchers = () => {
  for (const el of document.querySelectorAll("details.lang-switcher[open]")) {
    el.removeAttribute("open");
  }
};

document.addEventListener("click", (event) => {
  for (const el of document.querySelectorAll("details.lang-switcher[open]")) {
    if (!el.contains(event.target)) {
      el.removeAttribute("open");
    }
  }
});

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    closeSwitchers();
  }
});
