import { WAVE_LEVELS } from "../viewmodels/pillState";

interface WaveProps {
  /** Niveles de 0 a 1, del más viejo al más nuevo. */
  levels: number[];
}

/** Altura mínima de una barra: en silencio, la onda queda plana pero visible. */
const MIN_SCALE = 0.12;

/** Onda de audio de la píldora: una barra por nivel, la más nueva a la derecha. */
export function Wave({ levels }: WaveProps) {
  const recent = levels.slice(-WAVE_LEVELS);
  const bars = [
    ...Array<number>(WAVE_LEVELS - recent.length).fill(0),
    ...recent,
  ];

  return (
    <div className="pill-wave" aria-hidden="true">
      {bars.map((level, index) => (
        <span
          // Las barras no se reordenan: la posición es su identidad.
          key={index}
          className="pill-wave-bar"
          style={{
            transform: `scaleY(${String(MIN_SCALE + (1 - MIN_SCALE) * level)})`,
          }}
        />
      ))}
    </div>
  );
}
