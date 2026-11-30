/**
 * `use:fade` — images that take a moment to arrive fade in; images that are already
 * cached (or arrive within a few frames) just appear, so navigating never blinks.
 */
export function fade(img: HTMLImageElement) {
  if (img.complete && img.naturalWidth) return;
  let faded = false;
  const t = setTimeout(() => {
    if (img.complete && img.naturalWidth) return;
    faded = true;
    img.classList.add("fade");
  }, 80);
  const done = () => {
    clearTimeout(t);
    if (faded) requestAnimationFrame(() => img.classList.add("loaded"));
  };
  img.addEventListener("load", done, { once: true });
  img.addEventListener("error", done, { once: true });
  return { destroy: () => clearTimeout(t) };
}
