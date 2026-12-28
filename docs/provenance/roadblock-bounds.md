# Roadblock corridor directions

PC 1.3 roadblock builder 0x43DD30 uses a fresh road navigator. Its endpoint
builder at 0x76F4A0 reads the signed horizontal direction components of each
endpoint from the road segment and scales them by 1/127. A projected unit
vector reconstructed from a curve handle loses that scale and can widen the
road on grades. The stored handle length does not control this offset.
Measurements use the widths of twelve recorded walks and the installed
road data. No recorded positions or original code are included.

The PC initializer at 0x777D30 builds the endpoints with zero offset
and samples the resulting line at 0x7753E0 before measuring the target.
At 0x777770 the direction is normalized in three dimensions. Its horizontal
components project the lateral displacement from that sample. On a
narrowing bend the first line can already be offset by the road edge.
A recorded approach across such a bend put the old layout centre 41 cm
along the road from the measured position. The two-pass initialization
put all twelve centres within 1 mm in the installed road comparison.
