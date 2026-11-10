# Seamless rotation GIF / MP4

[Guide index](README.md) · [Export options](EXPORTS.md)

In **V recording**, choose **Capture: One full turn**, then an axis, frame
count and frame rate. The turn axis uses the camera’s chosen reference frame
(**Ctrl+B**: screen or molecule). Select **Terminal view** for the current dot/block style
or **Smooth render** for pixels. Enter renders the turn and opens the ordinary
GIF/MP4 naming window. Esc cancels. The live camera and trajectory are unchanged.

![Recording options configured for a seamless full turn](../assets/showcase/recording-options.png)

[Watch the full-turn example](GALLERY.md#seamless-rotation).

The exporter freezes the current scene, builds its meshes once and streams
frames through the existing GIF encoder. Angles are `2π i/N`, `i=0..N−1`, so
there is no duplicated end frame or pause at the seam. Timing is independent
of render throughput; GIF loops indefinitely. GIF needs no external encoder;
MP4 uses the existing optional FFmpeg integration.

