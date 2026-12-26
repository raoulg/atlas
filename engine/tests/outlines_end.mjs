// The page's model `M` as it is asked views of the program `name`, watched from a thread beside the script: a view it finds no end of is
// named, with what is opened and closed in it since, and so is one it fails at, where the script would run on or stop without saying which.
// A view takes well under a second.
import {Worker} from "node:worker_threads";

const LIMIT = 120;
// what is asked, in memory the thread reads while the script runs: the words, and how often there were new ones and how long they are
const words = new SharedArrayBuffer(1 << 16), count = new SharedArrayBuffer(8), said = Buffer.from(words), at = new Int32Array(count);
const asks = text => { Atomics.store(at, 1, said.write(text)); Atomics.add(at, 0, 1); };
const watch = new Worker(`
  const {words, count} = require("node:worker_threads").workerData, at = new Int32Array(count);
  let last = 0, since = 0;
  setInterval(() => {
    const now = Atomics.load(at, 0);
    [last, since] = [now, now === last ? since + 1 : 0];
    if (!now || since < ${LIMIT}) return;
    require("node:fs").writeSync(2, "the page finds no end of " + Buffer.from(words).toString("utf8", 0, Atomics.load(at, 1)) + "\\n");
    process.kill(process.pid, "SIGKILL");
  }, 1000);
`, {eval: true, workerData: {words, count}});
watch.unref();

export const limited = (M, name) => {
  let view = "";
  const named = ask => (...of) => { try { return ask(...of); } catch (e) { throw new Error(`the page fails at ${view}: ${e.message}`, {cause: e}); } };
  const step = (say, ask) => named((...of) => { asks(view = say(of[0])); return ask(...of); });
  const steps = {
    takeView: to => `${name} ${JSON.stringify(to)}`,
    openOutline: id => `${view}, then ${id} opened`,
    closeOutline: id => `${view}, then ${id} closed`,
  };
  return {
    ...M,
    ...Object.fromEntries(["outlinePlace", "outlineOf", "outlineLaid"].filter(k => M[k]).map(k => [k, named(M[k])])),
    ...Object.fromEntries(Object.entries(steps).filter(([k]) => M[k]).map(([k, say]) => [k, step(say, M[k])])),
  };
};
