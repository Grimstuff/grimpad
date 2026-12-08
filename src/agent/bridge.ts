import { attachAgentBridge } from "@grimdeck/kit/agent/bridge";
import { useTabsStore } from "../store/tabsStore";

export type GrimpadAgentOp =
  | "status"
  | "open"
  | "new_tab"
  | "read_tab"
  | "write_tab"
  | "save"
  | "activate"
  | "close_tab";

function snapshot() {
  const st = useTabsStore.getState();
  return {
    activeTabId: st.activeTabId,
    cursor: { line: st.cursorLine, column: st.cursorColumn },
    tabs: st.tabs.map((t) => {
      const model = st.getModel(t.id);
      return {
        id: t.id,
        title: t.title,
        path: t.path,
        language: t.language,
        isDirty: t.isDirty,
        viewMode: t.viewMode,
        lineCount: model ? model.getLineCount() : 0,
      };
    }),
  };
}

export function startAgentBridge(): void {
  attachAgentBridge<GrimpadAgentOp>(async (op, args) => {
    const st = useTabsStore.getState();
    switch (op) {
      case "status":
        return { ok: true, data: snapshot() };

      case "open": {
        const path = typeof args.path === "string" ? args.path.trim() : "";
        if (!path) return { ok: false, error: "Missing path" };
        await st.openPaths([path]);
        return { ok: true, data: snapshot() };
      }

      case "new_tab": {
        const id = st.createTab({
          title: typeof args.title === "string" ? args.title : undefined,
          content: typeof args.content === "string" ? args.content : "",
          language: typeof args.language === "string" ? args.language : undefined,
          activate: true,
        });
        return { ok: true, data: { id, ...snapshot() } };
      }

      case "read_tab": {
        const id = typeof args.id === "string" && args.id ? args.id : st.activeTabId;
        if (!id) return { ok: false, error: "No active tab" };
        const tab = st.tabs.find((t) => t.id === id);
        if (!tab) return { ok: false, error: `Unknown tab id: ${id}` };
        const model = st.getModel(id);
        return {
          ok: true,
          data: {
            id: tab.id,
            title: tab.title,
            path: tab.path,
            language: tab.language,
            isDirty: tab.isDirty,
            content: model ? model.getValue() : "",
          },
        };
      }

      case "write_tab": {
        const id = typeof args.id === "string" && args.id ? args.id : st.activeTabId;
        if (!id) return { ok: false, error: "No active tab" };
        if (typeof args.content !== "string") return { ok: false, error: "Missing content string" };
        const model = st.getModel(id);
        if (!model) return { ok: false, error: `Tab model not found: ${id}` };
        model.setValue(args.content);
        st.markDirty(id, true);
        return { ok: true, data: snapshot() };
      }

      case "save": {
        const id = typeof args.id === "string" && args.id ? args.id : st.activeTabId;
        if (!id) return { ok: false, error: "No active tab" };
        if (st.activeTabId !== id) st.activateTab(id);
        const saved = await useTabsStore.getState().saveActive();
        return saved
          ? { ok: true, data: snapshot() }
          : { ok: false, error: "Save cancelled or failed" };
      }

      case "activate": {
        const id = typeof args.id === "string" ? args.id : "";
        if (!id || !st.tabs.some((t) => t.id === id)) {
          return { ok: false, error: `Unknown tab id: ${id}` };
        }
        st.activateTab(id);
        return { ok: true, data: snapshot() };
      }

      case "close_tab": {
        const id = typeof args.id === "string" && args.id ? args.id : st.activeTabId;
        if (!id) return { ok: false, error: "No active tab" };
        const closed = await st.closeTab(id, { skipConfirm: Boolean(args.force) });
        return closed
          ? { ok: true, data: snapshot() }
          : { ok: false, error: "Tab close cancelled" };
      }

      default:
        return { ok: false, error: `Unknown op: ${String(op)}` };
    }
  });
}
