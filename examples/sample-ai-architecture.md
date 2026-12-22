---
flexuml: 1
type: ai-architecture
title: Support assistant
---

# Support assistant

Run-time architecture of a customer support assistant: an orchestrator agent answers with retrieval, a ticketing tool and a specialist agent, inside the company trust boundary.

```flexuml
id: sample-ai-architecture
elements:
- id: customer
  kind: actor
  name: Customer
  x: 40.0
  y: 200.0
  width: 90.0
  height: 120.0
- id: boundary
  kind: architecture_boundary
  name: Company trust boundary
  x: 200.0
  y: 40.0
  width: 900.0
  height: 600.0
- id: app
  kind: component
  name: Support web app
  x: 240.0
  y: 210.0
  width: 230.0
  height: 100.0
  stereotype: application
  parent: boundary
- id: guard
  kind: ai_guardrail
  name: Safety filter
  x: 240.0
  y: 90.0
  width: 200.0
  height: 90.0
  parent: boundary
- id: orchestrator
  kind: ai_agent
  name: Support orchestrator
  x: 540.0
  y: 210.0
  width: 210.0
  height: 100.0
  parent: boundary
  props:
    role: triage and answer
- id: memory
  kind: ai_memory
  name: Conversation memory
  x: 540.0
  y: 90.0
  width: 200.0
  height: 96.0
  parent: boundary
  props:
    sensitivity: personal data
- id: billing
  kind: ai_agent
  name: Billing specialist
  x: 840.0
  y: 90.0
  width: 210.0
  height: 100.0
  parent: boundary
  props:
    role: invoices and refunds
- id: index
  kind: ai_knowledge_store
  name: Help center index
  x: 840.0
  y: 340.0
  width: 200.0
  height: 110.0
  parent: boundary
  props:
    sensitivity: internal
- id: articles
  kind: ai_data_source
  name: Help articles
  x: 540.0
  y: 460.0
  width: 200.0
  height: 90.0
  parent: boundary
- id: llm
  kind: ai_model
  name: Chat model
  x: 1200.0
  y: 210.0
  width: 200.0
  height: 90.0
  props:
    model: general-chat
    provider: external vendor
- id: tickets
  kind: ai_tool
  name: Ticketing tool
  x: 1200.0
  y: 380.0
  width: 200.0
  height: 90.0
relationships:
- id: ask
  kind: data_flow
  from: customer
  to: app
  label: Question
  waypoints:
  - x: 185.0
    y: 248.0
- id: request
  kind: ai_invokes
  from: app
  to: orchestrator
  waypoints:
  - x: 505.0
    y: 288.4
  props:
    protocol: http
- id: screen
  kind: ai_guards
  from: guard
  to: orchestrator
  waypoints:
  - x: 515.0
    y: 150.0
  - x: 515.0
    y: 243.33333333333331
- id: history
  kind: data_flow
  from: orchestrator
  to: memory
  label: History
  waypoints:
  - x: 640.0
    y: 198.0
- id: prompt
  kind: ai_invokes
  from: orchestrator
  to: llm
  label: Prompt
  waypoints:
  - x: 975.0
    y: 226.6
- id: search
  kind: ai_retrieves
  from: orchestrator
  to: index
  waypoints:
  - x: 906.6666666666666
    y: 290.0
- id: ingest
  kind: data_flow
  from: articles
  to: index
  label: Chunks
  waypoints:
  - x: 906.6666666666666
    y: 490.0
- id: ticket
  kind: ai_invokes
  from: orchestrator
  to: tickets
  waypoints:
  - x: 1175.0
    y: 270.0
  - x: 1175.0
    y: 410.0
  props:
    protocol: mcp
- id: handoff
  kind: ai_delegates
  from: orchestrator
  to: billing
  waypoints:
  - x: 774.0
    y: 250.0
  - x: 774.0
    y: 156.66666666666666
  props:
    protocol: a2a
```
