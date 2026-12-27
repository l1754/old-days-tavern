import { DeckBrowser, type BrowseProps } from "./DeckBrowser";
import { useEffect, useMemo, useRef, useState } from "react";
import { bridge } from "./bridge";
import { groupDecks, cleanupGroups, isAbsoluteBackupPath } from "./deckLibrary";
import { Modal } from "./Modal";
import type { DeckExportReceipt, DeckLibraryInfo } from "./types";
import "./deck-library.css";

export function DeckLibraryPanel({
  releases,
  currentRelease,
  selectedId,
  onClose,
  onChanged,
  onSelectDeck,
  onBuild,
}: BrowseProps & {
  onBuild?: () => void;
  onClose: () => void;
  onChanged: () => void;
}) {
  const [library, setLibrary] = useState<DeckLibraryInfo | null>(null);
  const [tab, setTab] = useState<"browse" | "manage">("browse");
  const groups = useMemo(
    () => groupDecks(library?.entries ?? [], currentRelease, selectedId),
    [library, currentRelease, selectedId],
  );
  const duplicates = cleanupGroups(groups);
  const redundant = duplicates.reduce((n, items) => n + items.length - 1, 0);
  const [cleanupNotice, setCleanupNotice] = useState("");
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [receipt, setReceipt] = useState<DeckExportReceipt | null>(null);
  const [restoreNotice, setRestoreNotice] = useState("");
  const [importNotices, setImportNotices] = useState<string[]>([]);
  const [path, setPath] = useState("");
  const [folder, setFolder] = useState("");
  const [folderNotice, setFolderNotice] = useState("");
  const alive = useRef(true);
  const locked = useRef(false);
  async function perform(action: () => Promise<void>) {
    if (locked.current) return;
    locked.current = true;
    setBusy(true);
    setCleanupNotice("");
    setError("");
    try {
      await action();
    } catch (reason) {
      if (alive.current) setError(String(reason));
    } finally {
      locked.current = false;
      if (alive.current) setBusy(false);
    }
  }
  async function refresh() {
    const info = await bridge.deckLibraryInfo();
    if (alive.current) setLibrary(info);
  }
  async function switchFolder(target: string) {
    setFolderNotice("");
    if (target && !isAbsoluteBackupPath(target))
      throw new Error("请填写卡组文件夹的完整路径。");
    const next = await bridge.setDeckDirectory(target);
    onChanged();
    if (!alive.current) return;
    setLibrary(next);
    setReceipt(null);
    setRestoreNotice("");
    setImportNotices([]);
    setFolder("");
    setFolderNotice("已切换卡组目录，原目录的文件仍然保留。");
  }
  useEffect(() => {
    alive.current = true;
    void perform(refresh);
    return () => {
      alive.current = false;
    };
  }, []);
  function close() {
    alive.current = false;
    onClose();
  }
  async function exportSaved(ids: string[] | null) {
    setReceipt(null);
    const result = await bridge.exportDecks(ids);
    if (alive.current) setReceipt(result);
  }
  async function cleanup() {
    if (!library || !redundant) return;
    setReceipt(null);
    const result = await bridge.deduplicateDecks(library.directory, duplicates);
    onChanged();
    if (!alive.current) return;
    setReceipt(result.backup);
    setLibrary(result.library);

    setCleanupNotice(`已备份整个卡组库，清理了 ${redundant} 副重复卡组。`);
  }
  async function restore() {
    const source = path.trim();
    if (!isAbsoluteBackupPath(source))
      throw new Error("请输入备份文件的绝对路径，例如 C:\\备份\\decks.json。");
    setRestoreNotice("");
    setImportNotices([]);
    const result = await bridge.importDecks(source);
    if (!alive.current) return;
    setLibrary(result.library);
    setRestoreNotice(
      `恢复完成：导入 ${result.imported} 组，跳过重复 ${result.skipped} 组。冲突详情见提示。`,
    );
    setImportNotices(result.notices);
    onChanged();
  }
  async function removeDeck(id: string) {
    await bridge.deleteDeck(id);
    onChanged();
    if (alive.current) await refresh();
  }
  return (
    <Modal label="我的卡组库" onClose={close}>
      <section className="replay-panel deck-library" aria-busy={busy}>
        <header>
          <h2>我的卡组库</h2>
          <div className="library-tabs">
            <button
              aria-pressed={tab === "browse"}
              onClick={() => setTab("browse")}
            >
              浏览卡组
            </button>
            <button
              aria-pressed={tab === "manage"}
              onClick={() => setTab("manage")}
            >
              管理与备份{library?.notices.length ? " •" : ""}
            </button>
          </div>
          {onBuild && (
            <button disabled={busy} onClick={onBuild}>
              智能组牌
            </button>
          )}
          <button
            aria-label="刷新卡组库"
            disabled={busy}
            onClick={() =>
              void perform(async () => {
                await refresh();
                onChanged();
              })
            }
          >
            刷新
          </button>
          <button aria-label="关闭卡组库" onClick={close}>
            关闭
          </button>
        </header>
        {busy && <p role="status">正在处理卡组库…</p>}
        {error && <p role="alert">{error}</p>}
        {receipt && (
          <section
            className="deck-library-receipt"
            role="status"
            aria-label="导出结果"
          >
            <button className="receipt-close" onClick={() => setReceipt(null)}>
              收起
            </button>
            <h3>已导出 {receipt.count} 组</h3>
            <dl>
              <dt>JSON 备份</dt>
              <dd>{receipt.json_path}</dd>
              <dt>可读文本</dt>
              <dd>{receipt.text_path}</dd>
            </dl>
          </section>
        )}

        {library && (
          <div className="library-browse-pane" hidden={tab !== "browse"}>
            <DeckBrowser
              entries={library.entries}
              releases={releases}
              currentRelease={currentRelease}
              selectedId={selectedId}
              busy={busy}
              onSelectDeck={onSelectDeck}
              onDelete={(id) => void perform(() => removeDeck(id))}
              onExport={(id) => void perform(() => exportSaved([id]))}
            />
          </div>
        )}
        <div hidden={tab !== "manage"} className="library-manage">
          <section>
            <h3>文件与备份</h3>

            <div className="deck-library-actions">
              <button
                disabled={busy || !library}
                onClick={() =>
                  void perform(async () => {
                    await bridge.openDeckLibraryDirectory();
                  })
                }
              >
                打开卡组目录
              </button>
              <button
                disabled={busy || !library || library.entries.length === 0}
                onClick={() => void perform(() => exportSaved(null))}
              >
                导出整个卡组库（JSON + 文本）
              </button>
            </div>
            {library && (
              <>
                {" "}
                <dl>
                  <dt>实际卡组目录</dt>
                  <dd>{library.directory}</dd>
                  <dt>导出目录</dt>
                  <dd>{library.exports_directory}</dd>
                </dl>
                <ul aria-label="卡组库提示">
                  {library.notices.map((notice, index) => (
                    <li key={index}>{notice}</li>
                  ))}
                </ul>
              </>
            )}
          </section>{" "}
          <section aria-label="恢复卡组备份">
            <h3>从备份恢复</h3>
            <p id="deck-restore-help">
              仅限 JSON 备份，重复项跳过，冲突项保留。
            </p>
            <label htmlFor="deck-restore-path">备份文件绝对路径</label>
            <input
              id="deck-restore-path"
              aria-describedby="deck-restore-help"
              value={path}
              onChange={(event) => setPath(event.target.value)}
              placeholder="C:\备份\decks.json"
              disabled={busy}
            />
            <button
              disabled={busy || !path.trim()}
              onClick={() => void perform(restore)}
            >
              恢复备份
            </button>
            {restoreNotice && <p role="status">{restoreNotice}</p>}
            <ul aria-label="恢复提示">
              {importNotices.map((notice, index) => (
                <li key={index}>{notice}</li>
              ))}
            </ul>
          </section>
          <details className="deck-folder">
            <summary>更改卡组目录</summary>
            <label htmlFor="deck-folder">卡组文件夹完整路径</label>
            <input
              id="deck-folder"
              value={folder}
              disabled={busy}
              placeholder="D:\游戏存档\我的卡组"
              onChange={(e) => setFolder(e.target.value)}
            />
            <div className="deck-library-actions">
              <button
                disabled={busy || !folder.trim()}
                onClick={() => void perform(() => switchFolder(folder.trim()))}
              >
                切换到此目录
              </button>
              <button
                disabled={busy}
                onClick={() => void perform(() => switchFolder(""))}
              >
                使用默认目录
              </button>
            </div>
            {folderNotice && <p role="status">{folderNotice}</p>}
          </details>
          {redundant > 0 && (
            <details className="deck-folder">
              <summary>清理同卡池重复项（{redundant} 副）</summary>
              <p>只清理同一卡池内牌表相同的副本。操作前会自动导出完整备份。</p>
              <ul>
                {duplicates.map(([keep, ...others]) => (
                  <li key={keep.id}>
                    {keep.release_id} · 保留「{keep.name}」（{keep.id}），移除{" "}
                    {others.map((d) => `「${d.name}」（${d.id}）`).join("、")}
                  </li>
                ))}
              </ul>
              <button
                type="button"
                disabled={busy}
                onClick={() => void perform(cleanup)}
              >
                备份并清理 {redundant} 副重复卡组
              </button>
            </details>
          )}
          {cleanupNotice && <p role="status">{cleanupNotice}</p>}
        </div>
      </section>
    </Modal>
  );
}
