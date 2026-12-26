# Roadblock corridor directions

PC 1.3 roadblock builder 0x43DD30 uses a fresh road navigator. Its endpoint
builder at 0x76F4A0 reads the signed horizontal direction components of each
endpoint from the road segment and scales them by 1/127. A projected unit
vector reconstructed from a curve handle loses that scale and can widen the
road on grades. The stored handle length does not control this offset.
Measurements use the widths of twelve recorded walks and the installed
road data. No recorded positions or original code are included.
