import { getCurrentWindow } from "@tauri-apps/api/window";
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";

// Todas las ventanas cargan esta página. La etiqueta decide qué se dibuja y qué
// estilos globales aplican.
const { label } = getCurrentWindow();
document.documentElement.dataset.window = label;

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App windowLabel={label} />
  </React.StrictMode>,
);
