import { createRoot } from "react-dom/client";
import { App } from "./App";
import { fail, start } from "./store";
import "./index.css";

createRoot(document.getElementById("root")!).render(<App />);
start().catch(fail);
