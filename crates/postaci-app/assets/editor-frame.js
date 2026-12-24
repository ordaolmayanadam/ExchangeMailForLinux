// The writing area's own script, the only one its document runs (its Content-Security-Policy allows this script by
// its nonce: no inline handler, no javascript: link, no script in the text). Talks only to the page that holds the
// frame, by postMessage; the frame's origin is opaque, so it cannot reach into the page. See src/compose/editor.rs.
document.addEventListener("DOMContentLoaded", () => {
  const body = document.body;
  const post = (event) => parent.postMessage(event, "*");
  const changed = () => post({ kind: "changed" });

  // HTML entering the text, parsed where nothing in it acts (a template), without what would act once in the
  // document: a <meta> refresh navigates the frame even when inserted later, <base> and <link> point elsewhere,
  // frames and plugins load. Scripts would not run here anyway; they go too.
  const INERT = "meta,base,link,script,iframe,frame,frameset,object,embed,portal";
  const clean = (html) => {
    const t = document.createElement("template");
    t.innerHTML = html;
    t.content.querySelectorAll(INERT).forEach((n) => n.remove());
    return t.content;
  };
  const cleanHtml = (html) => {
    const div = document.createElement("div");
    div.appendChild(clean(html));
    return div.innerHTML;
  };

  // A caret in the text; at the start when the text was never clicked.
  const caret = () => {
    const s = getSelection();
    if (!s.rangeCount || !body.contains(s.anchorNode)) {
      const r = document.createRange();
      r.setStart(body, 0);
      r.collapse(true);
      s.removeAllRanges();
      s.addRange(r);
    }
    body.focus();
    return s;
  };

  const exec = (name, value) => {
    body.focus();
    document.execCommand(name, false, value == null ? null : value);
    changed();
  };

  const insertHtml = (html) => {
    caret();
    document.execCommand("insertHTML", false, html);
    changed();
  };

  document.addEventListener("input", changed);

  document.addEventListener("keydown", (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    const style = { b: "bold", i: "italic", u: "underline" }[key];
    if (style && !e.shiftKey) {
      e.preventDefault();
      exec(style);
    } else if (key === "Enter" || (key === "s" && !e.shiftKey)) {
      e.preventDefault();
      post({ kind: "key", key: e.key, ctrl: true, shift: e.shiftKey });
    }
  });

  // Pasted pictures go through the page: it decides between the text and an attachment (too large).
  document.addEventListener("paste", (e) => {
    const items = e.clipboardData ? Array.from(e.clipboardData.items) : [];
    const image = items.find((i) => i.kind === "file" && i.type.startsWith("image/"));
    if (!image) {
      // Pasted HTML (from a web page) goes in cleaned.
      const html = e.clipboardData && e.clipboardData.getData("text/html");
      if (html) {
        e.preventDefault();
        document.execCommand("insertHTML", false, cleanHtml(html));
        changed();
      }
      return;
    }
    e.preventDefault();
    const file = image.getAsFile();
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => post({ kind: "paste_image", data_uri: String(reader.result), size: file.size });
    reader.readAsDataURL(file);
  });

  // Files dragged over the text: the page (compose-drop.js) shows its drop area and attaches them. Never into the text
  // itself. These messages have no `kind`: they are not for the bridge. `hasFiles` is as in compose-drop.js.
  const hasFiles = (e) => {
    const types = Array.from((e.dataTransfer && e.dataTransfer.types) || []);
    return types.includes("Files") || (types.includes("text/uri-list") && !types.includes("text/html"));
  };
  let dragOver = null;
  document.addEventListener("dragenter", (e) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    dragOver = e.target;
    post({ drag: "over" });
  });
  document.addEventListener("dragover", (e) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
  });
  document.addEventListener("dragleave", (e) => {
    if (e.target !== dragOver) return;
    dragOver = null;
    post({ drag: "left" });
  });
  document.addEventListener("drop", (e) => {
    if (hasFiles(e)) {
      e.preventDefault();
      dragOver = null;
      post({ drag: "drop" });
      return;
    }
    // Dropped HTML goes in cleaned, where it was dropped.
    const html = e.dataTransfer && e.dataTransfer.getData("text/html");
    if (!html) return;
    e.preventDefault();
    const at = document.caretRangeFromPoint && document.caretRangeFromPoint(e.clientX, e.clientY);
    if (at) {
      const s = getSelection();
      s.removeAllRanges();
      s.addRange(at);
    }
    document.execCommand("insertHTML", false, cleanHtml(html));
    changed();
  });

  // A click on a link in the text edits it; it never opens.
  document.addEventListener("click", (e) => { if (e.target.closest && e.target.closest("a")) e.preventDefault(); });

  window.addEventListener("message", (e) => {
    if (e.source !== parent || !e.data || typeof e.data.cmd !== "string") return;
    const c = e.data;
    switch (c.cmd) {
      case "hello":
        post({ kind: "ready" });
        break;
      case "exec":
        exec(c.name, c.value);
        break;
      case "set_html":
        body.replaceChildren(clean(c.html));
        break;
      case "set_editable":
        body.contentEditable = c.on === true ? "true" : "false";
        break;
      case "get_html":
        post({ kind: "html", html: body.innerHTML });
        break;
      case "focus_start": {
        const s = getSelection();
        const r = document.createRange();
        r.setStart(body, 0);
        r.collapse(true);
        s.removeAllRanges();
        s.addRange(r);
        body.focus();
        break;
      }
      case "insert_image": {
        const img = document.createElement("img");
        img.src = c.src;
        insertHtml(img.outerHTML);
        break;
      }
      case "insert_text":
        caret();
        document.execCommand("insertText", false, c.text);
        changed();
        break;
      case "insert_link": {
        const s = caret();
        if (s.isCollapsed) {
          const a = document.createElement("a");
          a.href = c.href;
          a.textContent = c.href;
          insertHtml(a.outerHTML);
        } else {
          exec("createLink", c.href);
        }
        break;
      }
    }
  });

  post({ kind: "ready" });
});
