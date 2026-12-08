import ReactDOM from "react-dom/client";
import { ErrorBoundary } from "@grimdeck/kit/ErrorBoundary";
import App from "./App";

// StrictMode double-mount fights Monaco's single-editor lifecycle.
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <ErrorBoundary appName="Grimpad">
    <App />
  </ErrorBoundary>,
);
