// Files dragged over the compose window (see src/compose/view.rs): tells the page when to show its drop area, true or
// false over dioxus.send(), and hands a drop to #compose-drop, whose handler gets the files' paths from Dioxus.
// The writing area is a frame of its own: what happens over it comes as messages (assets/editor-frame.js).
// Dioxus runs this as the body of an async function and closes the channel when it returns: it must not return.
await (async () => {
  const FRAME_ID = "compose-editor";
  // Between the page and the frame one side says "left" before the other says "over".
  const LEFT_WAIT = 150;

  // WebKitGTK calls a file manager's files text/uri-list, never "Files". A link or a picture dragged from a web page
  // is a uri-list too, and comes with HTML.
  const hasFiles = (e) => {
    const types = Array.from((e.dataTransfer && e.dataTransfer.types) || []);
    return types.includes("Files") || (types.includes("text/uri-list") && !types.includes("text/html"));
  };

  let shown = false;
  let over = null; // the page's element under the drag; null over the frame or outside
  let leaving = 0;
  const show = (on) => {
    clearTimeout(leaving);
    if (shown === on) return;
    shown = on;
    dioxus.send(on);
  };
  // Nothing comes while the pointer rests: only leaving takes the area away, not silence.
  const left = () => {
    clearTimeout(leaving);
    leaving = setTimeout(() => show(false), LEFT_WAIT);
  };
  const drop = () => {
    over = null;
    show(false);
    const area = document.getElementById("compose-drop");
    if (area) area.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: new DataTransfer() }));
  };

  const taken = (e) => {
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
  };
  window.addEventListener("dragenter", (e) => {
    if (!hasFiles(e)) return;
    taken(e);
    over = e.target;
    show(true);
  }, true);
  window.addEventListener("dragover", (e) => {
    if (!hasFiles(e)) return;
    taken(e);
    over = e.target;
    show(true);
  }, true);
  window.addEventListener("dragleave", (e) => {
    // The next element's dragenter comes before this one's dragleave.
    if (e.target !== over) return;
    over = null;
    left();
  }, true);
  window.addEventListener("drop", (e) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    drop();
  }, true);
  window.addEventListener("message", (e) => {
    const frame = document.getElementById(FRAME_ID);
    if (!frame || e.source !== frame.contentWindow || !e.data) return;
    if (e.data.drag === "over") show(true);
    else if (e.data.drag === "left" && !over) left();
    else if (e.data.drag === "drop") drop();
  });

  await new Promise(() => {});
})();
