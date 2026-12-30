// The publisher's editor is below the introduction in a fixed-width iframe.
// Bring the actual controls into view, without changing its scripts or data.
if (self === top && location.protocol === "chrome-extension:" &&
    location.hostname === "__EDITOR_ID__") {
  addEventListener("load", () => {
    const frame = document.querySelector("iframe.__cookie-manager-frame");
    if (frame) frame.scrollIntoView({block: "center", behavior: "instant"});
  }, {once: true});
}
