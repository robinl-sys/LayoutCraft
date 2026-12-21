//! Templates of our own for File > New from template (todo T3-04): small starter drawings built from our own shapes and connectors, so no
//! template, stencil or artwork of anyone else is in them (`PROVENANCE.md`: written by the program, nothing copied). A page is US Letter, or
//! A4 when `metric` is set. The new drawing has no undo history: the template is how it starts.
use crate::Engine;

/// `(id, name, what it is)` of the built-in templates.
pub const BUILTIN_TEMPLATES: &[(&str, &str, &str)] = &[
    ("flowchart", "Flowchart", "Start, a step, a decision with a way back, and an end"),
    ("org-chart", "Org chart", "One head, three leads and two people under the first lead"),
    ("timeline", "Timeline", "A line with five milestones, labelled below"),
    ("network", "Network", "A router, a switch and three connected devices"),
    ("floor-plan", "Floor plan", "Three rooms around a hall, with a table in the hall"),
    ("cross-functional", "Cross-functional flowchart", "Three lanes with a request, a check, an approval, an order and a shipment"),
    ("basic-electrical", "Basic electrical", "A battery, a switch, a lamp, a resistor and an ammeter in one circuit"),
    ("bpmn", "BPMN diagram", "One pool with two lanes: an order is received, checked, approved or rejected, packed and shipped"),
];

/// Our own BPMN collaboration starter: hand-written for this template (nothing copied or taken from a file of another tool). It is read by
/// the same BPMN reader as an imported file, so the shapes are the BPMN stencil's masters with their Shape Data rows and the page exports as
/// a `.bpmn` file. Its bounds (900 x 620, with room for the labels under the events and gateway) fit inside both US Letter and A4.
const STARTER_BPMN: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" id="Definitions_Starter" name="BPMN diagram" targetNamespace="https://layoutcraft.invalid/builtin/bpmn-starter">
  <bpmn:collaboration id="Collaboration_Starter" name="Order handling">
    <bpmn:participant id="Participant_Starter" name="Order handling" processRef="Process_Starter"/>
  </bpmn:collaboration>
  <bpmn:process id="Process_Starter" name="Order handling" isExecutable="false">
    <bpmn:laneSet id="LaneSet_Starter">
      <bpmn:lane id="Lane_Sales" name="Sales">
        <bpmn:flowNodeRef>Start_Received</bpmn:flowNodeRef>
        <bpmn:flowNodeRef>Task_Check</bpmn:flowNodeRef>
        <bpmn:flowNodeRef>Gateway_Approved</bpmn:flowNodeRef>
        <bpmn:flowNodeRef>End_Rejected</bpmn:flowNodeRef>
      </bpmn:lane>
      <bpmn:lane id="Lane_Warehouse" name="Warehouse">
        <bpmn:flowNodeRef>Task_Pack</bpmn:flowNodeRef>
        <bpmn:flowNodeRef>Task_Ship</bpmn:flowNodeRef>
        <bpmn:flowNodeRef>End_Shipped</bpmn:flowNodeRef>
      </bpmn:lane>
    </bpmn:laneSet>
    <bpmn:startEvent id="Start_Received" name="Order received">
      <bpmn:outgoing>Flow_1</bpmn:outgoing>
    </bpmn:startEvent>
    <bpmn:userTask id="Task_Check" name="Check order">
      <bpmn:incoming>Flow_1</bpmn:incoming>
      <bpmn:outgoing>Flow_2</bpmn:outgoing>
    </bpmn:userTask>
    <bpmn:exclusiveGateway id="Gateway_Approved" name="Approved?" default="Flow_No">
      <bpmn:incoming>Flow_2</bpmn:incoming>
      <bpmn:outgoing>Flow_Yes</bpmn:outgoing>
      <bpmn:outgoing>Flow_No</bpmn:outgoing>
    </bpmn:exclusiveGateway>
    <bpmn:endEvent id="End_Rejected" name="Rejected">
      <bpmn:incoming>Flow_No</bpmn:incoming>
    </bpmn:endEvent>
    <bpmn:serviceTask id="Task_Pack" name="Pack goods">
      <bpmn:incoming>Flow_Yes</bpmn:incoming>
      <bpmn:outgoing>Flow_3</bpmn:outgoing>
    </bpmn:serviceTask>
    <bpmn:task id="Task_Ship" name="Ship goods">
      <bpmn:incoming>Flow_3</bpmn:incoming>
      <bpmn:outgoing>Flow_4</bpmn:outgoing>
    </bpmn:task>
    <bpmn:endEvent id="End_Shipped" name="Shipped">
      <bpmn:incoming>Flow_4</bpmn:incoming>
    </bpmn:endEvent>
    <bpmn:sequenceFlow id="Flow_1" sourceRef="Start_Received" targetRef="Task_Check"/>
    <bpmn:sequenceFlow id="Flow_2" sourceRef="Task_Check" targetRef="Gateway_Approved"/>
    <bpmn:sequenceFlow id="Flow_Yes" name="yes" sourceRef="Gateway_Approved" targetRef="Task_Pack">
      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression" language="text/plain">approved</bpmn:conditionExpression>
    </bpmn:sequenceFlow>
    <bpmn:sequenceFlow id="Flow_No" name="no" sourceRef="Gateway_Approved" targetRef="End_Rejected"/>
    <bpmn:sequenceFlow id="Flow_3" sourceRef="Task_Pack" targetRef="Task_Ship"/>
    <bpmn:sequenceFlow id="Flow_4" sourceRef="Task_Ship" targetRef="End_Shipped"/>
  </bpmn:process>
  <bpmndi:BPMNDiagram id="Diagram_Starter" name="Order handling">
    <bpmndi:BPMNPlane id="Plane_Starter" bpmnElement="Collaboration_Starter">
      <bpmndi:BPMNShape id="Shape_Participant" bpmnElement="Participant_Starter" isHorizontal="true">
        <dc:Bounds x="0" y="0" width="900" height="620"/>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Lane_Sales" bpmnElement="Lane_Sales" isHorizontal="true">
        <dc:Bounds x="30" y="0" width="870" height="310"/>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Lane_Warehouse" bpmnElement="Lane_Warehouse" isHorizontal="true">
        <dc:Bounds x="30" y="310" width="870" height="310"/>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Start_Received" bpmnElement="Start_Received">
        <dc:Bounds x="80" y="137" width="36" height="36"/>
        <bpmndi:BPMNLabel><dc:Bounds x="60" y="178" width="76" height="14"/></bpmndi:BPMNLabel>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_Check" bpmnElement="Task_Check">
        <dc:Bounds x="170" y="115" width="100" height="80"/>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Gateway_Approved" bpmnElement="Gateway_Approved" isMarkerVisible="true">
        <dc:Bounds x="320" y="130" width="50" height="50"/>
        <bpmndi:BPMNLabel><dc:Bounds x="322" y="186" width="46" height="14"/></bpmndi:BPMNLabel>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_End_Rejected" bpmnElement="End_Rejected">
        <dc:Bounds x="520" y="137" width="36" height="36"/>
        <bpmndi:BPMNLabel><dc:Bounds x="504" y="178" width="68" height="14"/></bpmndi:BPMNLabel>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_Pack" bpmnElement="Task_Pack">
        <dc:Bounds x="430" y="425" width="100" height="80"/>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_Ship" bpmnElement="Task_Ship">
        <dc:Bounds x="600" y="425" width="100" height="80"/>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_End_Shipped" bpmnElement="End_Shipped">
        <dc:Bounds x="790" y="447" width="36" height="36"/>
        <bpmndi:BPMNLabel><dc:Bounds x="774" y="488" width="68" height="14"/></bpmndi:BPMNLabel>
      </bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Edge_Flow_1" bpmnElement="Flow_1"><di:waypoint x="116" y="155"/><di:waypoint x="170" y="155"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_Flow_2" bpmnElement="Flow_2"><di:waypoint x="270" y="155"/><di:waypoint x="320" y="155"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_Flow_Yes" bpmnElement="Flow_Yes"><di:waypoint x="345" y="180"/><di:waypoint x="345" y="465"/><di:waypoint x="430" y="465"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_Flow_No" bpmnElement="Flow_No"><di:waypoint x="370" y="155"/><di:waypoint x="520" y="155"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_Flow_3" bpmnElement="Flow_3"><di:waypoint x="530" y="465"/><di:waypoint x="600" y="465"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_Flow_4" bpmnElement="Flow_4"><di:waypoint x="700" y="465"/><di:waypoint x="790" y="465"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</bpmn:definitions>
"##;

const ROUNDED: i32 = 1;
const ELLIPSE: i32 = 2;
const DIAMOND: i32 = 3;
const RECTANGLE: i32 = 0;
const TEXTBOX: i32 = 5;

impl Engine {
    /// Start a new drawing from the built-in template `id` (see `BUILTIN_TEMPLATES`).
    pub fn new_from_builtin(&mut self, id: &str, metric: bool) -> Result<(), String> {
        let (_, name, _) = BUILTIN_TEMPLATES.iter().find(|(known, ..)| *known == id).ok_or_else(|| format!("no built-in template {id}"))?;
        let (width, height) = if metric { (11.693, 8.268) } else { (11.0, 8.5) };
        self.new_blank(width, height, metric, name)?;
        match id {
            "flowchart" => self.template_flowchart(width, height)?,
            "org-chart" => self.template_org_chart(width, height)?,
            "network" => self.template_network(width, height)?,
            "floor-plan" => self.template_floor_plan(width, height)?,
            "cross-functional" => self.template_cross_functional(width, height)?,
            "basic-electrical" => self.template_electrical(width, height)?,
            "bpmn" => self.template_bpmn(width, height, name)?,
            _ => self.template_timeline(width, height)?,
        }
        self.history.clear();
        Ok(())
    }

    /// A shape of `kind` centred at (`cx`, `cy`) inches (y up), `w` by `h`, with `text`.
    fn template_shape(&mut self, kind: i32, cx: f64, cy: f64, w: f64, h: f64, text: &str) -> Result<String, String> {
        let id = self.draw(0, kind, cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0)?;
        if !text.is_empty() {
            self.edit(0, 8, &format!("{id}\n{text}"), 0.0, 0.0, 0.0, 0.0, 0)?;
        }
        Ok(id)
    }

    fn template_flowchart(&mut self, width: f64, height: f64) -> Result<(), String> {
        let x = width / 2.0;
        let top = height - 1.0;
        let start = self.template_shape(ROUNDED, x, top, 1.8, 0.7, "Start")?;
        let work = self.template_shape(RECTANGLE, x, top - 1.4, 2.0, 0.8, "Do the work")?;
        let check = self.template_shape(DIAMOND, x, top - 2.9, 2.4, 1.2, "Good enough?")?;
        let done = self.template_shape(ROUNDED, x, top - 4.4, 1.8, 0.7, "Done")?;
        let rework = self.template_shape(RECTANGLE, x + 3.6, top - 2.9, 2.0, 0.8, "Rework")?;
        self.add_connector(0, &start, None, &work, None)?;
        self.add_connector(0, &work, None, &check, None)?;
        self.add_connector(0, &check, None, &done, None)?;
        self.add_connector(0, &check, None, &rework, None)?;
        self.add_connector(0, &rework, None, &work, None)?;
        Ok(())
    }

    fn template_org_chart(&mut self, width: f64, height: f64) -> Result<(), String> {
        let x = width / 2.0;
        let top = height - 1.0;
        let head = self.template_shape(RECTANGLE, x, top, 2.2, 0.8, "Head of the team")?;
        let mut leads = Vec::new();
        for (n, name) in ["Lead one", "Lead two", "Lead three"].iter().enumerate() {
            leads.push(self.template_shape(RECTANGLE, x + (n as f64 - 1.0) * 3.2, top - 1.6, 2.2, 0.8, name)?);
            self.add_connector(0, &head, None, &leads[n], None)?;
        }
        for (n, name) in ["Person A", "Person B"].iter().enumerate() {
            let person = self.template_shape(RECTANGLE, x - 3.2 + (n as f64 - 0.5) * 2.5, top - 3.2, 2.0, 0.7, name)?;
            self.add_connector(0, &leads[0], None, &person, None)?;
        }
        Ok(())
    }

    fn template_timeline(&mut self, width: f64, height: f64) -> Result<(), String> {
        let y = height / 2.0;
        let line = self.draw(0, 6, 1.0, y, width - 1.0, y)?;
        let _ = line;
        let step = (width - 3.0) / 4.0;
        for (n, name) in ["Kick-off", "Design", "Build", "Test", "Launch"].iter().enumerate() {
            let cx = 1.5 + n as f64 * step;
            self.template_shape(ELLIPSE, cx, y, 0.35, 0.35, "")?;
            self.template_shape(TEXTBOX, cx, y - 0.7, 1.6, 0.5, name)?;
        }
        Ok(())
    }

    fn template_network(&mut self, width: f64, height: f64) -> Result<(), String> {
        let x = width / 2.0;
        let top = height - 1.2;
        let router = self.template_shape(ROUNDED, x, top, 2.0, 0.8, "Router")?;
        let switch = self.template_shape(RECTANGLE, x, top - 1.7, 2.6, 0.8, "Switch")?;
        self.add_connector(0, &router, None, &switch, None)?;
        for (n, name) in ["Server", "Workstation", "Printer"].iter().enumerate() {
            let device = self.template_shape(RECTANGLE, x + (n as f64 - 1.0) * 3.0, top - 3.6, 2.0, 0.8, name)?;
            self.add_connector(0, &switch, None, &device, None)?;
        }
        Ok(())
    }

    fn template_cross_functional(&mut self, width: f64, height: f64) -> Result<(), String> {
        // three lanes side by side, each a header and a body; the steps lie across them, left to right
        let margin = 0.5;
        let lane_w = (width - 2.0 * margin) / 3.0;
        let top = height - margin;
        let header_h = 0.65;
        let body_h = height - 2.0 * margin - header_h - 0.1;
        let body_cy = top - header_h - 0.1 - body_h / 2.0;
        let mut centers = Vec::new();
        for (n, name) in ["Customer", "Operations", "Delivery"].iter().enumerate() {
            let cx = margin + lane_w * (n as f64 + 0.5);
            centers.push(cx);
            self.template_shape(RECTANGLE, cx, top - header_h / 2.0, lane_w - 0.1, header_h, name)?;
            self.template_shape(RECTANGLE, cx, body_cy, lane_w - 0.1, body_h, "")?;
        }
        let first = top - header_h - 0.1 - 0.9;
        let second = first - 1.4;
        let request = self.template_shape(ROUNDED, centers[0], first, 1.5, 0.7, "Request")?;
        let check = self.template_shape(RECTANGLE, centers[0], second, 1.6, 0.7, "Check details")?;
        let approve = self.template_shape(DIAMOND, centers[1], first, 1.7, 0.9, "Approve?")?;
        let record = self.template_shape(RECTANGLE, centers[1], second, 1.6, 0.7, "Record order")?;
        let ship = self.template_shape(ROUNDED, centers[2], first, 1.5, 0.7, "Ship")?;
        self.add_connector(0, &request, None, &check, None)?;
        self.add_connector(0, &check, None, &approve, None)?;
        self.add_connector(0, &approve, None, &record, None)?;
        self.add_connector(0, &record, None, &ship, None)?;
        Ok(())
    }

    fn template_electrical(&mut self, width: f64, height: f64) -> Result<(), String> {
        // one circuit loop: battery, switch and lamp along the top, resistor and ammeter along the bottom
        let margin = 1.0;
        let left = margin + 1.0;
        let mid = width / 2.0;
        let right = width - margin - 1.0;
        let top = height - 1.6;
        let bottom = 1.6;
        let battery = self.template_shape(RECTANGLE, left, top, 2.0, 0.8, "Battery 12 V")?;
        let switch = self.template_shape(ROUNDED, mid, top, 1.8, 0.7, "Switch")?;
        let lamp = self.template_shape(ELLIPSE, right, top, 1.5, 0.9, "Lamp")?;
        let resistor = self.template_shape(RECTANGLE, right, bottom, 2.0, 0.7, "Resistor")?;
        let ammeter = self.template_shape(ELLIPSE, left, bottom, 1.5, 0.9, "Ammeter")?;
        self.add_connector(0, &battery, None, &switch, None)?;
        self.add_connector(0, &switch, None, &lamp, None)?;
        self.add_connector(0, &lamp, None, &resistor, None)?;
        self.add_connector(0, &resistor, None, &ammeter, None)?;
        self.add_connector(0, &ammeter, None, &battery, None)?;
        Ok(())
    }

    /// The BPMN collaboration starter: the same reader and BPMN stencil masters as an imported `.bpmn` file, drawn on the blank page the
    /// template already made, so its page size and units stay as chosen and the drawing exports back as `.bpmn`.
    fn template_bpmn(&mut self, width: f64, height: f64, name: &str) -> Result<(), String> {
        self.import_bpmn_template(STARTER_BPMN.as_bytes(), name, width, height).map(|_| ()).map_err(|e| format!("the BPMN template did not draw: {e}"))
    }

    fn template_floor_plan(&mut self, width: f64, height: f64) -> Result<(), String> {
        // three rooms along the top, a hall below them with a table; walls are plain rectangles, our own drawing
        let margin = 1.0;
        let room_w = (width - 2.0 * margin) / 3.0;
        let room_h = (height - 2.0 * margin) * 0.45;
        let top = height - margin;
        for (n, name) in ["Office", "Meeting room", "Storage"].iter().enumerate() {
            let cx = margin + room_w * (n as f64 + 0.5);
            self.template_shape(RECTANGLE, cx, top - room_h / 2.0, room_w - 0.15, room_h, name)?;
        }
        let hall_h = height - 2.0 * margin - room_h - 0.15;
        let hall_cy = margin + hall_h / 2.0;
        self.template_shape(RECTANGLE, width / 2.0, hall_cy, width - 2.0 * margin, hall_h, "Hall")?;
        self.template_shape(RECTANGLE, width / 2.0, hall_cy, 3.2, 0.9, "Table")?;
        Ok(())
    }
}
