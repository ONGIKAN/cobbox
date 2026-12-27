/**
 * CodeMirror 6 编辑器封装：JS 语法高亮 + oneDark 主题 + 自动换行。
 * 不引入 @codemirror/basic-setup，扩展按最小需要组合。
 */

import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { javascript } from '@codemirror/lang-javascript';
import { oneDark } from '@codemirror/theme-one-dark';

/**
 * 在 `parent` 中创建编辑器视图，初始文档为 `initialDoc`；
 * 文档变化时回调 `onChange`（传入当前完整文档字符串）。
 */
export function createEditorView(
  parent: HTMLElement,
  initialDoc: string,
  onChange: (doc: string) => void,
): EditorView {
  return new EditorView({
    parent,
    state: EditorState.create({
      doc: initialDoc,
      extensions: [
        javascript(),
        oneDark,
        EditorView.lineWrapping,
        EditorView.updateListener.of((update) => {
          if (update.docChanged) onChange(update.state.doc.toString());
        }),
      ],
    }),
  });
}
