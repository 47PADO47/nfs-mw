# PC tyre effects

In the PC 1.3 vehicle presentation path, 0x7564C0 dispatches to 0x746750.
0x744C00 checks the local view targets. For other connections 0x750E20
records frame visibility and a minimum eye distance. 0x4AAB60 measures the
three-dimensional distance, and the tyre pass uses a limit of 80. The
contact mask and slip are checked before the individual wheel call to
0x745580. 0x7451A0 disconnects producers and clears the road buffers.

The host uses its existing physical wheel skid signal and a frustum test.
This establishes the source and lifetime of the marks. Exact opacity,
renderer visibility history and material-specific thresholds remain unverified.
