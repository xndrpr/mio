/** `use:fade` — adds `.loaded` when the image has decoded, for a smooth fade-in. */
export function fade(img: HTMLImageElement) {
  img.classList.add("fade");
  const done = () => img.classList.add("loaded");
  if (img.complete && img.naturalWidth) done();
  else {
    img.addEventListener("load", done, { once: true });
    img.addEventListener("error", done, { once: true });
  }
}
