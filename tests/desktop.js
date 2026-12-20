// Runs only in debug builds with an isolated temporary profile.
window.addEventListener("DOMContentLoaded", async () => {
  const sleep = () => new Promise((r) => setTimeout(r, 100));
  const finish = (code) =>
    window.ipc.postMessage(
      JSON.stringify({ rid: 0, op: "smoke", payload: code }),
    );
  const wait = async (fn) => {
    for (let i = 0; i < 65; i++) {
      if (fn()) return true;
      await sleep();
    }
    return false;
  };
  const cmd = () =>
    document.querySelector(
      window.desktopOS === "windows"
        ? '[data-shell="cmd"]'
        : '[data-shell="shell"]',
    );
  if (!(await wait(cmd))) return finish(91);
  if (!document.querySelector(".brand img").naturalWidth) return finish(92);
  const picker = document.querySelector(".tabs select[name=language]");
  if (!picker || picker.options.length !== 24) return finish(95);
  for (const [code, dir] of [
    ["ar", "rtl"],
    ["sv", "ltr"],
  ]) {
    picker.value = code;
    picker.dispatchEvent(new Event("change", { bubbles: true }));
    if (
      !(await wait(
        () => document.documentElement.lang === code && document.dir === dir,
      ))
    )
      return finish(96);
  }
  cmd().click();
  if (
    !(await wait(
      () =>
        document.querySelector(".xterm-rows")?.textContent.trim().length > 0,
    ))
  )
    return finish(93);
  if (document.querySelector(".error")) return finish(94);
  finish(0);
});
