document.addEventListener("contextmenu", (e) => e.preventDefault(), true);
document.addEventListener(
  "keydown",
  (e) => {
    if (
      (e.ctrlKey || e.metaKey) &&
      e.key.toLowerCase() === "a" &&
      !(
        e.target instanceof Element &&
        e.target.closest("input,textarea,[contenteditable=true]")
      )
    )
      e.preventDefault();
  },
  true,
);
