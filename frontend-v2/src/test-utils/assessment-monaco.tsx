import { useLayoutEffect, useRef } from "react";
import type { EditorProps, Monaco } from "@monaco-editor/react";
import type { editor } from "monaco-editor";

/** Mirrors Monaco owning its text buffer and keeping a model for each path. */
export function MockAssessmentMonaco({
  path, defaultValue, onChange, onMount, options,
}: Pick<EditorProps, "path" | "defaultValue" | "onChange" | "onMount" | "options">) {
  const textarea = useRef<HTMLTextAreaElement>(null);
  const models = useRef(new Map<string | undefined, string>());
  const activePath = useRef(path);
  const changeHandler = useRef(onChange);
  changeHandler.current = onChange;

  useLayoutEffect(() => {
    activePath.current = path;
    const value = models.current.get(path) ?? defaultValue ?? "";
    models.current.set(path, value);
    textarea.current!.value = value;
  }, [path]); // In Monaco, a default value only seeds a newly selected model.

  useLayoutEffect(() => {
    onMount?.({
      getModel: () => ({
        getValue: () => textarea.current?.value ?? "",
        getFullModelRange: () => ({}),
        pushEditOperations: (_selection: unknown, [edit]: { text: string }[]) => {
          textarea.current!.value = edit.text;
          models.current.set(activePath.current, edit.text);
          changeHandler.current?.(edit.text, { changes: [] } as unknown as editor.IModelContentChangedEvent);
        },
        isDisposed: () => false,
        dispose: () => {},
      }),
      pushUndoStop: () => {},
    } as unknown as editor.IStandaloneCodeEditor, {} as Monaco);
  }, [onMount]);

  return <textarea
    ref={textarea}
    aria-label="Assessment code editor"
    readOnly={options?.readOnly}
    onChange={event => {
      const value = event.target.value;
      models.current.set(activePath.current, value);
      onChange?.(value, { changes: [] } as unknown as editor.IModelContentChangedEvent);
    }}
  />;
}
