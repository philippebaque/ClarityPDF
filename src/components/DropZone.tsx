import { FileUp, ShieldCheck } from "lucide-react";
import { TranslationStrings } from "../i18n/types";

interface DropZoneProps {
  t: TranslationStrings;
  isDragging: boolean;
  onChooseFile: () => void;
}

export function DropZone({ t, isDragging, onChooseFile }: DropZoneProps) {
  return (
    <main className="dropzone-wrapper">
      <div className={`dropzone-card ${isDragging ? "dragging" : ""}`}>
        <div className="dropzone-icon">
          <FileUp size={40} strokeWidth={1.75} />
        </div>
        <h1>{t.dropTitle}</h1>
        <p className="dropzone-subtitle">{t.dropSubtitle}</p>
        <button type="button" className="btn btn-primary btn-lg" onClick={onChooseFile}>
          <FileUp size={18} />
          <span>{t.choosePdfButton}</span>
        </button>
        <p className="dropzone-hint">{t.dropHint}</p>
        <div className="privacy-pill">
          <ShieldCheck size={15} />
          <span>{t.privacyNote}</span>
        </div>
      </div>
    </main>
  );
}
