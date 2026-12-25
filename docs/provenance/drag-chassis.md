# Drag race chassis provenance

- Date: 2026-12-25.
- Spec: [drag race chassis rules](../specs/drag-chassis.md).
- Sources: locally inspected original PC v1.3 executable. Proprietary code is a behavioral reference only; no
  executable bytes or decompiled code are included.
- Ghidra reference SHA-256: `80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`.
- Lateral grip `0068d5f0` and traction `0068d640` are shared by both chassis and test only the driver style; reverse
  gear is applied after the drag branch. The simple chassis step `006b2870` calls both and raises its downforce scale
  to at least 1.5 for the same style.
- Tire assists of the full chassis, `006a9b40`: the drag style selects the 0.1 stability gain and resets the burnout
  fields. The full chassis wheel forces `006aa020` multiply the yaw torque by 1.6. The simple chassis wheel forces
  `006ac480` have no such branch.
- The drift step `006a9760` clears a running drift for staging or the drag style and returns.
- The full chassis step calls the same two scale routines and carries the 1.5 downforce constant (`006b2036`). Its
  larger-of rule was read on the simple chassis only.
- The behavior selector `0067f0d0` gives the drag damage and engine classes to every car with the drag style, so these
  rules are not limited to the player.
- Engine: the shift-bonus routine `00693010` and heat routine `006930f0` reject cars without a person; the event engine
  step `006b00f0` and its rev-limiter test have no such gate. In one recorded PC drag start a computer opponent with an
  8,500 rpm red line reached 9,303 rpm in first gear.
