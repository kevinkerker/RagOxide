// devicePixelRatio as reactive state: a change of the Windows scaling or of the browser
// zoom draws the pages anew (M14).
let ratio = $state(
  typeof devicePixelRatio === "number" && devicePixelRatio > 0 ? devicePixelRatio : 1,
);

function follow(): void {
  if (typeof matchMedia === "undefined") return;
  matchMedia(`(resolution: ${ratio}dppx)`).addEventListener(
    "change",
    () => {
      ratio = devicePixelRatio > 0 ? devicePixelRatio : 1;
      follow();
    },
    { once: true },
  );
}

follow();

export const pixels = {
  get ratio(): number {
    return ratio;
  },
};
