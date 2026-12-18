---
flexuml: 1
type: component
title: Hub packages (synthetic)
---

# Hub packages (synthetic)

```flexuml
id: diagram
elements:
- id: pkg01
  kind: package
  name: Pkg 1
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg01_n0
  kind: component
  name: Service 0-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg01
- id: pkg01_n1
  kind: component
  name: Store 0-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg01
- id: pkg01_n2
  kind: component
  name: Registry 0-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg01
- id: pkg01_n3
  kind: component
  name: Gateway 0-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg01
- id: pkg01_n4
  kind: component
  name: Adapter 0-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg01
- id: pkg02
  kind: package
  name: Pkg 2
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg02_n0
  kind: component
  name: Store 1-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg02
- id: pkg02_n1
  kind: component
  name: Registry 1-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg02
- id: pkg02_n2
  kind: component
  name: Gateway 1-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg02
- id: pkg02_n3
  kind: component
  name: Adapter 1-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg02
- id: pkg02_n4
  kind: component
  name: Worker 1-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg02
- id: pkg02_n5
  kind: component
  name: Service 1-5
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg02
- id: pkg03
  kind: package
  name: Pkg 3
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg03_n0
  kind: component
  name: Registry 2-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg03
- id: pkg03_n1
  kind: component
  name: Gateway 2-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg03
- id: pkg03_n2
  kind: component
  name: Adapter 2-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg03
- id: pkg03_n3
  kind: component
  name: Worker 2-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg03
- id: pkg03_n4
  kind: component
  name: Service 2-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg03
- id: pkg03_n5
  kind: component
  name: Store 2-5
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg03
- id: pkg04
  kind: package
  name: Pkg 4
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg04_n0
  kind: component
  name: Gateway 3-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg04
- id: pkg04_n1
  kind: component
  name: Adapter 3-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg04
- id: pkg04_n2
  kind: component
  name: Worker 3-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg04
- id: pkg04_n3
  kind: interface
  name: IPort 3-3
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: pkg04
- id: pkg05
  kind: package
  name: Pkg 5
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg05_n0
  kind: component
  name: Adapter 4-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg05
- id: pkg05_n1
  kind: component
  name: Worker 4-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg05
- id: pkg05_n2
  kind: component
  name: Service 4-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg05
- id: pkg05_n3
  kind: component
  name: Store 4-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg05
- id: pkg05_n4
  kind: component
  name: Registry 4-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg05
- id: pkg06
  kind: package
  name: Pkg 6
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg06_n0
  kind: component
  name: Worker 5-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg06
- id: pkg06_n1
  kind: component
  name: Service 5-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg06
- id: pkg06_n2
  kind: component
  name: Store 5-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg06
- id: pkg06_n3
  kind: component
  name: Registry 5-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg06
- id: pkg06_n4
  kind: component
  name: Gateway 5-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg06
- id: pkg06_n5
  kind: interface
  name: IPort 5-5
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: pkg06
- id: pkg07
  kind: package
  name: Pkg 7
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg07_n0
  kind: component
  name: Service 6-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg07
- id: pkg07_n1
  kind: component
  name: Store 6-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg07
- id: pkg07_n2
  kind: component
  name: Registry 6-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg07
- id: pkg07_n3
  kind: component
  name: Gateway 6-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg07
- id: pkg08
  kind: package
  name: Pkg 8
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg08_n0
  kind: component
  name: Store 7-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg08
- id: pkg08_n1
  kind: component
  name: Registry 7-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg08
- id: pkg08_n2
  kind: component
  name: Gateway 7-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg08
- id: pkg08_n3
  kind: component
  name: Adapter 7-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg08
- id: pkg08_n4
  kind: interface
  name: IPort 7-4
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: pkg08
- id: pkg09
  kind: package
  name: Pkg 9
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg09_n0
  kind: component
  name: Registry 8-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg09
- id: pkg09_n1
  kind: component
  name: Gateway 8-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg09
- id: pkg09_n2
  kind: component
  name: Adapter 8-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg09
- id: pkg09_n3
  kind: component
  name: Worker 8-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg09
- id: pkg09_n4
  kind: component
  name: Service 8-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg09
- id: pkg09_n5
  kind: component
  name: Store 8-5
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg09
- id: pkg10
  kind: package
  name: Pkg 10
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg10_n0
  kind: component
  name: Gateway 9-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg10
- id: pkg10_n1
  kind: component
  name: Adapter 9-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg10
- id: pkg10_n2
  kind: component
  name: Worker 9-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg10
- id: pkg10_n3
  kind: interface
  name: IPort 9-3
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: pkg10
- id: pkg11
  kind: package
  name: Pkg 11
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg11_n0
  kind: component
  name: Adapter 10-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg11
- id: pkg11_n1
  kind: component
  name: Worker 10-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg11
- id: pkg11_n2
  kind: component
  name: Service 10-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg11
- id: pkg11_n3
  kind: component
  name: Store 10-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg11
- id: pkg11_n4
  kind: component
  name: Registry 10-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg11
- id: pkg12
  kind: package
  name: Pkg 12
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg12_n0
  kind: component
  name: Worker 11-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg12
- id: pkg12_n1
  kind: component
  name: Service 11-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg12
- id: pkg12_n2
  kind: component
  name: Store 11-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg12
- id: pkg12_n3
  kind: component
  name: Registry 11-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg12
- id: pkg12_n4
  kind: component
  name: Gateway 11-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg12
- id: pkg12_n5
  kind: interface
  name: IPort 11-5
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: pkg12
- id: pkg13
  kind: package
  name: Pkg 13
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg13_n0
  kind: component
  name: Service 12-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg13
- id: pkg13_n1
  kind: component
  name: Store 12-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg13
- id: pkg13_n2
  kind: component
  name: Registry 12-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg13
- id: pkg13_n3
  kind: component
  name: Gateway 12-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg13
- id: pkg14
  kind: package
  name: Pkg 14
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg14_n0
  kind: component
  name: Store 13-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg14
- id: pkg14_n1
  kind: component
  name: Registry 13-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg14
- id: pkg14_n2
  kind: component
  name: Gateway 13-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg14
- id: pkg14_n3
  kind: component
  name: Adapter 13-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg14
- id: pkg14_n4
  kind: interface
  name: IPort 13-4
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: pkg14
- id: pkg15
  kind: package
  name: Pkg 15
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg15_n0
  kind: component
  name: Registry 14-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg15
- id: pkg15_n1
  kind: component
  name: Gateway 14-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg15
- id: pkg15_n2
  kind: component
  name: Adapter 14-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg15
- id: pkg15_n3
  kind: component
  name: Worker 14-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg15
- id: pkg15_n4
  kind: component
  name: Service 14-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg15
- id: pkg15_n5
  kind: component
  name: Store 14-5
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg15
- id: pkg16
  kind: package
  name: Pkg 16
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg16_n0
  kind: component
  name: Gateway 15-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg16
- id: pkg16_n1
  kind: component
  name: Adapter 15-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg16
- id: pkg16_n2
  kind: component
  name: Worker 15-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg16
- id: pkg16_n3
  kind: component
  name: Service 15-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg16
- id: pkg17
  kind: package
  name: Pkg 17
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: pkg17_n0
  kind: component
  name: Adapter 16-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg17
- id: pkg17_n1
  kind: component
  name: Worker 16-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg17
- id: pkg17_n2
  kind: component
  name: Service 16-2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg17
- id: pkg17_n3
  kind: component
  name: Store 16-3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg17
- id: pkg17_n4
  kind: component
  name: Registry 16-4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: pkg17
- id: sub01
  kind: package
  name: Sub 1
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: pkg02
- id: sub01_n0
  kind: component
  name: Engine 1-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: sub01
- id: sub01_n1
  kind: component
  name: Engine 1-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: sub01
- id: sub04
  kind: package
  name: Sub 4
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: pkg05
- id: sub04_n0
  kind: component
  name: Engine 4-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: sub04
- id: sub04_n1
  kind: component
  name: Engine 4-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: sub04
- id: sub08
  kind: package
  name: Sub 8
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: pkg09
- id: sub08_n0
  kind: component
  name: Engine 8-0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: sub08
- id: sub08_n1
  kind: component
  name: Engine 8-1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: sub08
- id: perr
  kind: package
  name: Errors
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: perr_n0
  kind: component
  name: Fault 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: perr
- id: perr_n1
  kind: component
  name: Fault 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: perr
- id: perr_n2
  kind: component
  name: Fault 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: perr
- id: perr_n3
  kind: component
  name: Fault 3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: perr
- id: perr_n4
  kind: component
  name: Fault 4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: perr
- id: perr_n5
  kind: component
  name: Fault 5
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: perr
- id: perr_n6
  kind: component
  name: Fault 6
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: perr
- id: perr_n7
  kind: component
  name: Fault 7
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: perr
- id: note0
  kind: note
  name: Remark about the design
  x: 0.0
  y: 0.0
  width: 200.0
  height: 100.0
- id: note1
  kind: note
  name: Remark about the design
  x: 0.0
  y: 0.0
  width: 200.0
  height: 100.0
- id: note2
  kind: note
  name: Remark about the design
  x: 0.0
  y: 0.0
  width: 200.0
  height: 100.0
relationships:
- id: r01
  kind: dependency
  from: pkg01_n0
  to: pkg01_n1
  label: call
- id: r02
  kind: dependency
  from: pkg01_n1
  to: pkg01_n2
- id: r03
  kind: dependency
  from: pkg01_n2
  to: pkg01_n3
- id: r04
  kind: dependency
  from: pkg02_n0
  to: pkg02_n1
  label: call
- id: r05
  kind: dependency
  from: pkg02_n1
  to: pkg02_n2
- id: r06
  kind: dependency
  from: pkg02_n2
  to: pkg02_n3
- id: r07
  kind: dependency
  from: pkg02_n3
  to: pkg02_n4
- id: r08
  kind: dependency
  from: pkg03_n0
  to: pkg03_n1
  label: call
- id: r09
  kind: dependency
  from: pkg03_n1
  to: pkg03_n2
- id: r10
  kind: dependency
  from: pkg03_n2
  to: pkg03_n3
- id: r11
  kind: dependency
  from: pkg03_n3
  to: pkg03_n4
- id: r12
  kind: dependency
  from: pkg04_n0
  to: pkg04_n1
  label: call
- id: r13
  kind: dependency
  from: pkg04_n1
  to: pkg04_n2
- id: r14
  kind: dependency
  from: pkg05_n0
  to: pkg05_n1
  label: call
- id: r15
  kind: dependency
  from: pkg05_n1
  to: pkg05_n2
- id: r16
  kind: dependency
  from: pkg05_n2
  to: pkg05_n3
- id: r17
  kind: dependency
  from: pkg06_n0
  to: pkg06_n1
  label: call
- id: r18
  kind: dependency
  from: pkg06_n1
  to: pkg06_n2
- id: r19
  kind: dependency
  from: pkg06_n2
  to: pkg06_n3
- id: r20
  kind: dependency
  from: pkg06_n3
  to: pkg06_n4
- id: r21
  kind: dependency
  from: pkg07_n0
  to: pkg07_n1
  label: call
- id: r22
  kind: dependency
  from: pkg07_n1
  to: pkg07_n2
- id: r23
  kind: dependency
  from: pkg08_n0
  to: pkg08_n1
  label: call
- id: r24
  kind: dependency
  from: pkg08_n1
  to: pkg08_n2
- id: r25
  kind: dependency
  from: pkg08_n2
  to: pkg08_n3
- id: r26
  kind: dependency
  from: pkg09_n0
  to: pkg09_n1
  label: call
- id: r27
  kind: dependency
  from: pkg09_n1
  to: pkg09_n2
- id: r28
  kind: dependency
  from: pkg09_n2
  to: pkg09_n3
- id: r29
  kind: dependency
  from: pkg09_n3
  to: pkg09_n4
- id: r30
  kind: dependency
  from: pkg10_n0
  to: pkg10_n1
  label: call
- id: r31
  kind: dependency
  from: pkg10_n1
  to: pkg10_n2
- id: r32
  kind: dependency
  from: pkg11_n0
  to: pkg11_n1
  label: call
- id: r33
  kind: dependency
  from: pkg11_n1
  to: pkg11_n2
- id: r34
  kind: dependency
  from: pkg11_n2
  to: pkg11_n3
- id: r35
  kind: dependency
  from: pkg12_n0
  to: pkg12_n1
  label: call
- id: r36
  kind: dependency
  from: pkg12_n1
  to: pkg12_n2
- id: r37
  kind: dependency
  from: pkg12_n2
  to: pkg12_n3
- id: r38
  kind: dependency
  from: pkg12_n3
  to: pkg12_n4
- id: r39
  kind: dependency
  from: pkg13_n0
  to: pkg13_n1
  label: call
- id: r40
  kind: dependency
  from: pkg13_n1
  to: pkg13_n2
- id: r41
  kind: dependency
  from: pkg14_n0
  to: pkg14_n1
  label: call
- id: r42
  kind: dependency
  from: pkg14_n1
  to: pkg14_n2
- id: r43
  kind: dependency
  from: pkg14_n2
  to: pkg14_n3
- id: r44
  kind: dependency
  from: pkg15_n0
  to: pkg15_n1
  label: call
- id: r45
  kind: dependency
  from: pkg15_n1
  to: pkg15_n2
- id: r46
  kind: dependency
  from: pkg15_n2
  to: pkg15_n3
- id: r47
  kind: dependency
  from: pkg15_n3
  to: pkg15_n4
- id: r48
  kind: dependency
  from: pkg16_n0
  to: pkg16_n1
  label: call
- id: r49
  kind: dependency
  from: pkg16_n1
  to: pkg16_n2
- id: r50
  kind: dependency
  from: pkg17_n0
  to: pkg17_n1
  label: call
- id: r51
  kind: dependency
  from: pkg17_n1
  to: pkg17_n2
- id: r52
  kind: dependency
  from: pkg17_n2
  to: pkg17_n3
- id: r53
  kind: dependency
  from: pkg02_n0
  to: sub01_n0
  label: api
- id: r54
  kind: dependency
  from: sub01_n0
  to: sub01_n1
- id: r55
  kind: dependency
  from: pkg05_n0
  to: sub04_n0
  label: api
- id: r56
  kind: dependency
  from: sub04_n0
  to: sub04_n1
- id: r57
  kind: dependency
  from: pkg09_n0
  to: sub08_n0
  label: api
- id: r58
  kind: dependency
  from: sub08_n0
  to: sub08_n1
- id: r59
  kind: dependency
  from: pkg02_n0
  to: pkg01_n0
  label: rpc
- id: r60
  kind: dependency
  from: pkg03_n0
  to: pkg01_n0
  label: rpc
- id: r61
  kind: dependency
  from: pkg04_n0
  to: pkg01_n0
  label: rpc
- id: r62
  kind: dependency
  from: pkg05_n0
  to: pkg01_n0
  label: rpc
- id: r63
  kind: dependency
  from: pkg06_n0
  to: pkg01_n0
  label: rpc
- id: r64
  kind: dependency
  from: pkg07_n0
  to: pkg01_n0
  label: rpc
- id: r65
  kind: dependency
  from: pkg08_n0
  to: pkg01_n0
  label: rpc
- id: r66
  kind: dependency
  from: pkg09_n0
  to: pkg01_n0
  label: rpc
- id: r67
  kind: dependency
  from: pkg10_n0
  to: pkg01_n0
  label: rpc
- id: r68
  kind: dependency
  from: pkg11_n0
  to: pkg01_n0
  label: rpc
- id: r69
  kind: dependency
  from: pkg12_n0
  to: pkg01_n0
  label: rpc
- id: r70
  kind: dependency
  from: pkg13_n0
  to: pkg01_n0
  label: rpc
- id: r71
  kind: dependency
  from: pkg14_n0
  to: pkg01_n0
  label: rpc
- id: r72
  kind: dependency
  from: pkg03_n1
  to: pkg15_n0
  label: evt
- id: r73
  kind: dependency
  from: pkg04_n1
  to: pkg15_n0
  label: evt
- id: r74
  kind: dependency
  from: pkg05_n1
  to: pkg15_n0
  label: evt
- id: r75
  kind: dependency
  from: pkg06_n1
  to: pkg15_n0
  label: evt
- id: r76
  kind: dependency
  from: pkg07_n1
  to: pkg15_n0
  label: evt
- id: r77
  kind: dependency
  from: pkg08_n1
  to: pkg15_n0
  label: evt
- id: r78
  kind: dependency
  from: pkg09_n1
  to: pkg15_n0
  label: evt
- id: r79
  kind: dependency
  from: pkg10_n1
  to: pkg15_n0
  label: evt
- id: r80
  kind: dependency
  from: pkg11_n1
  to: pkg15_n0
  label: evt
- id: r81
  kind: dependency
  from: pkg12_n1
  to: pkg15_n0
  label: evt
- id: r82
  kind: dependency
  from: pkg01_n2
  to: pkg06_n0
  label: sql
- id: r83
  kind: dependency
  from: pkg02_n2
  to: pkg07_n0
  label: sql
- id: r84
  kind: dependency
  from: pkg03_n2
  to: pkg08_n0
  label: sql
- id: r85
  kind: dependency
  from: pkg04_n2
  to: pkg09_n0
  label: sql
- id: r86
  kind: dependency
  from: pkg05_n2
  to: pkg10_n0
  label: sql
- id: r87
  kind: dependency
  from: pkg06_n2
  to: pkg11_n0
  label: sql
- id: r88
  kind: dependency
  from: pkg07_n2
  to: pkg12_n0
  label: sql
- id: r89
  kind: dependency
  from: pkg08_n2
  to: pkg13_n0
  label: sql
- id: r90
  kind: dependency
  from: pkg09_n2
  to: pkg14_n0
  label: sql
- id: r91
  kind: dependency
  from: pkg10_n2
  to: pkg15_n0
  label: sql
- id: r92
  kind: dependency
  from: pkg11_n2
  to: pkg16_n0
  label: sql
- id: r93
  kind: dependency
  from: pkg12_n2
  to: pkg17_n0
  label: sql
- id: r94
  kind: dependency
  from: pkg13_n2
  to: pkg01_n0
  label: sql
- id: r95
  kind: dependency
  from: pkg14_n2
  to: pkg02_n0
  label: sql
- id: r96
  kind: dependency
  from: pkg15_n2
  to: pkg03_n0
  label: sql
- id: r97
  kind: dependency
  from: pkg16_n2
  to: pkg04_n0
  label: sql
- id: r98
  kind: dependency
  from: pkg17_n2
  to: pkg05_n0
  label: sql
- id: r99
  kind: dependency
  from: pkg01_n1
  to: pkg02_n1
  label: bus
- id: r100
  kind: dependency
  from: pkg04_n1
  to: pkg05_n1
  label: bus
- id: r101
  kind: dependency
  from: pkg07_n1
  to: pkg08_n1
  label: bus
- id: r102
  kind: dependency
  from: pkg10_n1
  to: pkg11_n1
  label: bus
- id: r103
  kind: dependency
  from: pkg13_n1
  to: pkg14_n1
  label: bus
- id: r104
  kind: dependency
  from: pkg16_n1
  to: pkg17_n1
  label: bus
- id: r105
  kind: realization
  from: pkg05_n2
  to: pkg04_n3
- id: r106
  kind: realization
  from: pkg07_n1
  to: pkg04_n3
- id: r107
  kind: realization
  from: pkg07_n2
  to: pkg06_n5
- id: r108
  kind: realization
  from: pkg10_n1
  to: pkg06_n5
- id: r109
  kind: realization
  from: pkg09_n2
  to: pkg08_n4
- id: r110
  kind: realization
  from: pkg13_n1
  to: pkg08_n4
- id: r111
  kind: realization
  from: pkg11_n2
  to: pkg10_n3
- id: r112
  kind: realization
  from: pkg16_n1
  to: pkg10_n3
- id: r113
  kind: realization
  from: pkg13_n2
  to: pkg12_n5
- id: r114
  kind: realization
  from: pkg02_n1
  to: pkg12_n5
- id: r115
  kind: realization
  from: pkg15_n2
  to: pkg14_n4
- id: r116
  kind: realization
  from: pkg05_n1
  to: pkg14_n4
- id: r117
  kind: generalization
  from: pkg03_n1
  to: perr_n2
- id: r118
  kind: generalization
  from: pkg04_n1
  to: perr_n3
- id: r119
  kind: generalization
  from: pkg05_n1
  to: perr_n0
- id: r120
  kind: generalization
  from: pkg06_n1
  to: perr_n1
- id: r121
  kind: generalization
  from: pkg07_n1
  to: perr_n2
- id: r122
  kind: generalization
  from: pkg08_n1
  to: perr_n3
- id: r123
  kind: generalization
  from: pkg09_n1
  to: perr_n0
- id: r124
  kind: generalization
  from: pkg10_n1
  to: perr_n1
- id: r125
  kind: association
  from: note0
  to: pkg01_n0
- id: r126
  kind: association
  from: note1
  to: pkg06_n0
- id: r127
  kind: association
  from: note2
  to: pkg11_n0
```
