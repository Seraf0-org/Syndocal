export const stageOverlayHandleScreenSizePx = 22;
export const stageOverlayHandleMinimumHitSizePx = 16;
export const stageOverlayHandleGapScreenPx = 6;
export const stageFixtureYawHandleScreenSizePx = 22;

export const stageWorldPerCssPixel = (
  viewBox: { width: number; height: number },
  viewportPixelSize: { width: number; height: number } | null,
) => {
  if (
    viewportPixelSize
    && Number.isFinite(viewportPixelSize.width)
    && Number.isFinite(viewportPixelSize.height)
    && viewportPixelSize.width > 0
    && viewportPixelSize.height > 0
  ) {
    return Math.max(
      viewBox.width / viewportPixelSize.width,
      viewBox.height / viewportPixelSize.height,
    );
  }
  return Math.max(viewBox.width, viewBox.height) / 100;
};

export const stageOverlayHandleWorldSize = (worldPerCssPixel: number) =>
  stageOverlayHandleScreenSizePx * worldPerCssPixel;

export const stageOverlayHandleWorldRadius = (worldPerCssPixel: number) =>
  stageOverlayHandleWorldSize(worldPerCssPixel) / 2;

export const stageFixtureYawHandleWorldRadius = (worldPerCssPixel: number) =>
  (stageFixtureYawHandleScreenSizePx * worldPerCssPixel) / 2;

export const stageOverlayHandleWorldOffsetFromEdge = (worldPerCssPixel: number) =>
  (stageOverlayHandleScreenSizePx / 2 + stageOverlayHandleGapScreenPx) * worldPerCssPixel;

/** Clockwise plan angle (0 = up) of the way a fixture faces. Beams leave along
 * the mounting +Z axis, which is down the plan at yaw 0 and turns toward +X, the
 * same as the 3D view. A fixture drawn as a row of cells keeps its mark square
 * to that row, because the plan turns stored cell offsets clockwise. */
export const stageFixtureFacingDegrees = (fixture: { yaw: number; facesBeam: boolean }) =>
  fixture.facesBeam ? 180 - fixture.yaw : fixture.yaw;

/** Yaw that makes a fixture face along a plan offset; inverse of the above. */
export const stageFixtureYawTowardOffset = (dx: number, dz: number, facesBeam: boolean) => {
  const facing = (Math.atan2(dz, dx) * 180) / Math.PI + 90;
  return ((facesBeam ? 180 - facing : facing) + 360) % 360;
};

/** Clockwise plan angle a fixture body is drawn at. */
export const stageFixtureBodyDegrees = (fixture: { yaw: number; singleCell: boolean }) =>
  fixture.singleCell ? -fixture.yaw : fixture.yaw;

export const stageFixtureYawHandlePoint = (
  fixture: { x: number; z: number; height: number; yaw: number; facesBeam: boolean },
  worldPerCssPixel: number,
) => {
  const angle = ((stageFixtureFacingDegrees(fixture) - 90) * Math.PI) / 180;
  const distance = fixture.height / 2
    + (stageFixtureYawHandleScreenSizePx / 2 + stageOverlayHandleGapScreenPx) * worldPerCssPixel;
  return {
    x: fixture.x + Math.cos(angle) * distance,
    z: fixture.z + Math.sin(angle) * distance,
  };
};
