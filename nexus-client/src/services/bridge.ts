/**
 * Мост между React и Rust.
 *
 * В собранном приложении (Tauri) все вызовы идут через IPC `invoke`.
 * В обычном браузере (предпросмотр интерфейса) включается явно помеченный
 * демо-режим — только для того, чтобы UI можно было показать без сборки.
 */
import { convertFileSrc, invoke as tauriInvoke } from "@tauri-apps/api/core";

export const isTauri =
  typeof window !== "undefined" &&
  ("__TAURI_INTERNALS__" in window || "__TAURI__" in window);

export class ApiError extends Error {
  code: string;
  constructor(code: string, message: string) {
    super(message);
    this.code = code;
    this.name = "ApiError";
  }
}

function normalizeError(error: unknown): ApiError {
  if (typeof error === "string") return new ApiError("error", error);
  if (error && typeof error === "object") {
    const obj = error as { code?: string; message?: string };
    if (obj.message) return new ApiError(obj.code ?? "error", obj.message);
    return new ApiError("error", JSON.stringify(error));
  }
  return new ApiError("error", "Неизвестная ошибка");
}

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri) {
    const demo = await import("./demoApi");
    return demo.demoInvoke<T>(cmd, args);
  }
  try {
    return await tauriInvoke<T>(cmd, args);
  } catch (e) {
    throw normalizeError(e);
  }
}

/** Подписка на события бэкенда (в демо-режиме — заглушка). */
export async function on<T>(
  event: string,
  handler: (payload: T) => void
): Promise<() => void> {
  if (!isTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  const unlisten = await listen<T>(event, (e) => handler(e.payload));
  return unlisten;
}

/** Локальный файл → URL для webview (скриншоты, скины). */
export function fileUrl(path: string): string {
  if (!isTauri || !path) return "";
  try {
    return convertFileSrc(path);
  } catch {
    return "";
  }
}
