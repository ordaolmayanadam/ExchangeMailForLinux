// The page side of the writing area's bridge (see src/compose/editor.rs): passes commands from dioxus.recv() to the
// frame and the frame's events to dioxus.send(). Only messages from the frame's own window are passed on.
// Dioxus runs this as the body of an async function and closes the channel when it returns: it must not return.
await (async () => {
  const FRAME_ID = "compose-editor";
  // Commands after which typing goes on in the frame: the frame gets the keyboard first.
  const FOCUSING = new Set(["exec", "focus_start", "insert_image", "insert_text", "insert_link"]);
  const pause = (ms) => new Promise((done) => setTimeout(done, ms));

  let frame;
  for (;;) {
    frame = document.getElementById(FRAME_ID);
    if (frame && frame.contentWindow) break;
    await pause(25);
  }

  let ready = false;
  window.addEventListener("message", (e) => {
    if (e.source !== frame.contentWindow || !e.data || typeof e.data.kind !== "string") return;
    if (e.data.kind === "ready") {
      if (ready) return;
      ready = true;
    }
    dioxus.send(e.data);
  });

  // The frame says ready when its document loads, which may have happened before this listener: ask until it answers.
  (async () => {
    while (!ready) {
      frame.contentWindow.postMessage({ cmd: "hello" }, "*");
      await pause(50);
    }
  })();

  for (;;) {
    const c = await dioxus.recv();
    if (FOCUSING.has(c.cmd)) frame.focus();
    frame.contentWindow.postMessage(c, "*");
  }
})();
