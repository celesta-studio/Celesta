// Adapted from fframes' render-bench/vs-remotion/scene.jsx; see LICENSE.
import { Assets, Composition, Font, Group, Rect, Text, useCurrentFrame } from '@celesta.studio/react';
import { Circle } from '@celesta.studio/shapes';

const WIDTH = 3840;
const HEIGHT = 2160;
const NODES = 100_000;
const PANELS = 20;
const PER_PANEL = NODES / PANELS;
const TEXT_STEP = 100;
const PANELS_OF_CIRCLES = Array.from({ length: PANELS }, (_, panel) =>
  Array.from({ length: PER_PANEL }, (_, index) => panel * PER_PANEL + index)
    .filter(slot => slot % TEXT_STEP !== 0));
const DIGITS = Array.from({ length: NODES / TEXT_STEP }, (_, index) => index * TEXT_STEP);
const HEX = Array.from({ length: 256 }, (_, value) => value.toString(16).padStart(2, '0'));

function radius(slot: number, frame: number) {
  if (slot % 10 !== 1) return 16 + slot % 4 * 4;
  const phase = (slot + frame) % 60;
  const t = phase <= 30 ? phase / 30 : (60 - phase) / 30;
  return 16 + 12 * t * t * (3 - 2 * t);
}

function Grid() {
  const frame = useCurrentFrame();
  return (
    <>
      <Rect width={WIDTH} height={HEIGHT} fill="#18202c" />
      <Group scaleX={WIDTH / 1000} scaleY={HEIGHT / 1000}>
        {PANELS_OF_CIRCLES.map((slots, panel) => (
          <Group key={panel} x={panel % 5 * 200} y={Math.floor(panel / 5) * 250}>
            {slots.map(slot => {
              const id = (slot + frame * 37) % NODES;
              const fill = `#${HEX[(id * 13 + frame * 17) % 256]}${HEX[(id * 7 + frame * 29) % 256]}${HEX[(id * 3 + frame * 43) % 256]}`;
              return (
                <Circle key={slot} anchorX={0.5} anchorY={0.5} radius={radius(slot, frame)} fill={fill}
                  x={32 + (slot * 13 + frame * 3) % 128}
                  y={32 + (slot * 17 + frame * 5) % 176} />
              );
            })}
          </Group>
        ))}
        {DIGITS.map(slot => {
          const panel = Math.floor(slot / PER_PANEL);
          const index = slot % PER_PANEL / TEXT_STEP;
          const id = (slot + frame * 37) % NODES;
          return (
            <Text key={slot} fontFamily="DM Sans" fontSize={16} color="#ffffff" anchorY="baseline"
              x={panel % 5 * 200 + 24 + index % 10 * 16}
              y={Math.floor(panel / 5) * 250 + 40 + Math.floor(index / 10) * 40}>
              {String((id + frame) % 10)}
            </Text>
          );
        })}
      </Group>
    </>
  );
}

export default function Root() {
  return (
    <Composition width={WIDTH} height={HEIGHT} fps={30} durationInFrames={303}>
      <Assets>
        <Font src="./DMSans-Regular.ttf" />
      </Assets>
      <Grid />
    </Composition>
  );
}
