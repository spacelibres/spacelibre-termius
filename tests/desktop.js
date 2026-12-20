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
  const button = (name) =>
    Array.from(document.querySelectorAll("button")).find(
      (b) => b.textContent.trim() === name,
    );
  if (!(await wait(() => button("命令提示符")))) return finish(91);
  if (!document.querySelector(".brand img").naturalWidth) return finish(92);
  button("命令提示符").click();
  if (
    !(await wait(() =>
      document.querySelector(".xterm-rows")?.textContent.includes(">"),
    ))
  )
    return finish(93);
  if (document.querySelector(".error")) return finish(94);
  finish(0);
});
