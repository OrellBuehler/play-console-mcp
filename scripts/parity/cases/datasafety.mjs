import { APP, c, fixture, post } from "../lib.mjs";

const route = post(`${APP}/dataSafety`, {});

export default [
  c("update_data_safety", { csv: "Question ID,Response\nA,true" }, [route], "inline csv"),
  c("update_data_safety", { file_path: fixture("safety.csv") }, [route], "file"),
  c("update_data_safety", { file_path: "/nonexistent/safety.csv" }, [route], "missing file"),
  c("update_data_safety", {}, [route], "no source"),
  c("update_data_safety", { csv: "a", file_path: fixture("safety.csv") }, [route], "both sources"),
  c("update_data_safety", { csv: "  \n" }, [route], "empty csv"),
  c(
    "update_data_safety",
    { csv: "a" },
    [post(`${APP}/dataSafety`, { status: 400, body: "bad csv" })],
    "upstream error",
  ),
];
