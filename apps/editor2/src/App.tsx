/**
 * CobBox2 编辑器主界面：左侧 CodeMirror 工程 JSON 编辑面板，右侧 Phaser 舞台面板；
 * 顶部工具栏提供运行 / 停止、分数读数与状态行（运行态 + 错误信息）。
 *
 * 无头环境限制：编辑器与舞台均未在浏览器实绘交互验证；引擎胶水链路未实跑。
 */

import { useEffect, useRef, useState } from 'react';
import { makeExampleProject, type CompiledProject } from '@cobbox/cobbox2';
import type { EditorView } from '@codemirror/view';
import { createEditorView } from './editor';
import { StagePreview } from './preview';
import { EngineHost } from './engine-host';
import './styles.css';

/** 初始编辑器内容：内置示例工程的 JSON 序列化形态 */
const INITIAL_DOC = JSON.stringify(makeExampleProject(), null, 2);

export function App() {
  const editorHostRef = useRef<HTMLDivElement | null>(null);
  const stageHostRef = useRef<HTMLDivElement | null>(null);
  const editorViewRef = useRef<EditorView | null>(null);
  const previewRef = useRef<StagePreview | null>(null);
  const hostRef = useRef<EngineHost | null>(null);
  const docRef = useRef<string>(INITIAL_DOC);

  const [running, setRunning] = useState(false);
  const [score, setScore] = useState<number | string>(0);
  const [error, setError] = useState('');

  useEffect(() => {
    const editorHost = editorHostRef.current;
    const stageHost = stageHostRef.current;
    if (!editorHost || !stageHost) return;

    const preview = new StagePreview();
    previewRef.current = preview;
    const host = new EngineHost(preview, stageHost, {
      onRunningChange: setRunning,
      onScore: setScore,
      onError: setError,
    });
    hostRef.current = host;

    const view = createEditorView(editorHost, INITIAL_DOC, (doc) => {
      docRef.current = doc;
    });
    editorViewRef.current = view;

    return () => {
      host.destroy();
      preview.destroy();
      view.destroy();
    };
  }, []);

  const handleRun = (): void => {
    const stageHost = stageHostRef.current;
    if (!stageHost) return;

    let project: CompiledProject;
    try {
      project = JSON.parse(docRef.current) as CompiledProject;
    } catch (err) {
      setError(err instanceof Error ? `JSON 解析失败：${err.message}` : String(err));
      return;
    }

    setError('');
    previewRef.current?.init(stageHost, project.stage);
    hostRef.current?.start(project);
  };

  const handleStop = (): void => {
    hostRef.current?.stop();
  };

  return (
    <div className="editor2-app">
      <header className="editor2-toolbar">
        <button type="button" onClick={handleRun} disabled={running}>
          运行
        </button>
        <button type="button" onClick={handleStop} disabled={!running}>
          停止
        </button>
        <span className="editor2-score">分数：{score}</span>
        <span className="editor2-status">{running ? '引擎运行中' : '已停止'}</span>
        {error ? <span className="editor2-error">{error}</span> : null}
      </header>
      <div className="editor2-body">
        <div className="editor2-pane editor2-editor" ref={editorHostRef} />
        <div className="editor2-pane editor2-stage" ref={stageHostRef} />
      </div>
    </div>
  );
}
