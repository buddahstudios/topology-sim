use eframe::egui;
use egui::Color32;
use noise::{NoiseFn, Perlin, Fbm};
use std::f64::consts::PI;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 700.0])
            .with_title("Topology Simulation"),
        ..Default::default()
    };
    eframe::run_native(
        "Topology Simulation",
        options,
        Box::new(|_cc| Ok(Box::new(TopoApp::new()))),
    )
}

// ── Terrain ───────────────────────────────────────────────────

struct Terrain {
    width: usize,
    height: usize,
    heightmap: Vec<Vec<f64>>,
    slopemap: Vec<Vec<f64>>,
    seed: u32,
    scale: f64,
    octaves: usize,
    water_level: f64,
}

impl Terrain {
    fn new(width: usize, height: usize) -> Self {
        let mut terrain = Terrain {
            width,
            height,
            heightmap: vec![vec![0.0; width]; height],
            slopemap:  vec![vec![0.0; width]; height],
            seed: 42,
            scale: 70.0,
            octaves: 6,
            water_level: 0.3,
        };
        terrain.generate();
        terrain
    }

    fn generate(&mut self) {
        let mut fbm = Fbm::<Perlin>::new(self.seed);
        fbm.octaves = self.octaves.clamp(1, 6);

        let mut min_val = f64::MAX;
        let mut max_val = f64::MIN;

        for y in 0..self.height {
            for x in 0..self.width {
                let nx = x as f64 / self.scale;
                let ny = y as f64 / self.scale;
                let val = fbm.get([nx, ny]);
                self.heightmap[y][x] = val;
                if val < min_val { min_val = val; }
                if val > max_val { max_val = val; }
            }
        }

        let range = max_val - min_val;
        for y in 0..self.height {
            for x in 0..self.width {
                self.heightmap[y][x] = (self.heightmap[y][x] - min_val) / range;
            }
        }

        self.compute_slopes();
    }

    fn compute_slopes(&mut self) {
        let w = self.width;
        let h = self.height;
        let mut max_slope = 0.0_f64;

        for y in 0..h {
            for x in 0..w {
                let xm1 = if x > 0 { x - 1 } else { 0 };
                let xp1 = if x < w - 1 { x + 1 } else { w - 1 };
                let ym1 = if y > 0 { y - 1 } else { 0 };
                let yp1 = if y < h - 1 { y + 1 } else { h - 1 };

                let gx = self.heightmap[ym1][xp1] + 2.0 * self.heightmap[y][xp1] + self.heightmap[yp1][xp1]
                       - self.heightmap[ym1][xm1] - 2.0 * self.heightmap[y][xm1] - self.heightmap[yp1][xm1];

                let gy = self.heightmap[yp1][xm1] + 2.0 * self.heightmap[yp1][x] + self.heightmap[yp1][xp1]
                       - self.heightmap[ym1][xm1] - 2.0 * self.heightmap[ym1][x] - self.heightmap[ym1][xp1];

                let slope = (gx * gx + gy * gy).sqrt();
                self.slopemap[y][x] = slope;
                if slope > max_slope { max_slope = slope; }
            }
        }

        if max_slope > 0.0 {
            for y in 0..h {
                for x in 0..w {
                    self.slopemap[y][x] /= max_slope;
                }
            }
        }
    }

    fn is_water(&self, x: usize, y: usize) -> bool {
        self.heightmap[y][x] < self.water_level
    }

    // Count water neighbors in a small radius -- used for boundary penalty
    fn water_proximity(&self, x: usize, y: usize, radius: i32) -> f64 {
        let mut count = 0;
        let mut total = 0;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx >= 0 && ny >= 0
                    && nx < self.width as i32
                    && ny < self.height as i32
                {
                    total += 1;
                    if self.is_water(nx as usize, ny as usize) {
                        count += 1;
                    }
                }
            }
        }
        if total > 0 { count as f64 / total as f64 } else { 0.0 }
    }

    fn elevation_color(&self, elevation: f64) -> Color32 {
        let wl = self.water_level;

        if elevation < wl {
            let t = (elevation / wl.max(0.001)) as f32;
            return Color32::from_rgb(
                (20.0 + t * 40.0) as u8,
                (60.0 + t * 80.0) as u8,
                (140.0 + t * 80.0) as u8,
            );
        }

        let land = (elevation - wl) / (1.0 - wl).max(0.001);

        match land {
            l if l < 0.05 => Color32::from_rgb(194, 178, 128),
            l if l < 0.3  => {
                let t = ((l - 0.05) / 0.25) as f32;
                Color32::from_rgb(
                    (80.0 + t * 20.0) as u8,
                    (160.0 - t * 20.0) as u8,
                    (60.0 - t * 10.0) as u8,
                )
            }
            l if l < 0.55 => {
                let t = ((l - 0.3) / 0.25) as f32;
                Color32::from_rgb(
                    (100.0 + t * 40.0) as u8,
                    (140.0 - t * 40.0) as u8,
                    (50.0 - t * 10.0) as u8,
                )
            }
            l if l < 0.8  => {
                let t = ((l - 0.55) / 0.25) as f32;
                Color32::from_rgb(
                    (140.0 + t * 30.0) as u8,
                    (120.0 + t * 20.0) as u8,
                    (100.0 + t * 20.0) as u8,
                )
            }
            _ => {
                let t = ((land - 0.8) / 0.2).clamp(0.0, 1.0) as f32;
                Color32::from_rgb(
                    (170.0 + t * 85.0) as u8,
                    (170.0 + t * 85.0) as u8,
                    (180.0 + t * 75.0) as u8,
                )
            }
        }
    }

    fn zone_name(&self, elevation: f64) -> &'static str {
        let wl = self.water_level;
        if elevation < wl { return "Water"; }
        let land = (elevation - wl) / (1.0 - wl).max(0.001);
        match land {
            l if l < 0.05 => "Beach",
            l if l < 0.3  => "Lowland",
            l if l < 0.55 => "Highland",
            l if l < 0.8  => "Mountain",
            _             => "Snow",
        }
    }
}

// ── Perception Ray Result ─────────────────────────────────────

struct RayResult {
    angle: f64,
    blocked: bool,
    _total_slope: f64,
    avg_slope: f64,
    _min_elev: f64,
    _max_elev: f64,
    water_proximity: f64,  // how close this ray runs to water
}

// ── Agent ─────────────────────────────────────────────────────

struct Agent {
    x: f64,
    y: f64,
    heading: f64,
    energy: f64,
    trail: Vec<(f64, f64)>,
    max_trail: usize,
    goal_x: f64,
    goal_y: f64,
    reached_goal: bool,
    steps_taken: u32,

    // Navigation
    goal_bias: f64,
    uphill_cost: f64,
    downhill_discount: f64,
    base_cost: f64,
    slope_threshold: f64,

    // Non-determinism
    exploration_rate: f64,   // chance per step of ignoring goal and exploring (0-1)
    noise_scale: f64,        // how much random noise affects ray scoring
    momentum: f64,           // how much current heading resists change (0-1)
    boundary_penalty: f64,   // penalty for rays running near water boundaries

    // Perception
    perception_range: f64,
    perception_arc: f64,
    perception_rays: usize,
    perception_steps: usize,

    // Internal state
    last_rays: Vec<RayResult>,
    explore_countdown: u32,  // steps remaining in exploration mode
}

impl Agent {
    fn new(x: f64, y: f64, goal_x: f64, goal_y: f64) -> Self {
        Agent {
            x,
            y,
            heading: 0.0,
            energy: 500.0,
            trail: Vec::new(),
            max_trail: 500,
            goal_x,
            goal_y,
            reached_goal: false,
            steps_taken: 0,
            goal_bias: 0.4,
            uphill_cost: 8.0,
            downhill_discount: 0.3,
            base_cost: 0.5,
            slope_threshold: 0.4,
            exploration_rate: 0.05,
            noise_scale: 1.5,
            momentum: 0.3,
            boundary_penalty: 3.0,
            perception_range: 20.0,
            perception_arc: 180.0,
            perception_rays: 9,
            perception_steps: 5,
            last_rays: Vec::new(),
            explore_countdown: 0,
        }
    }

    fn distance_to_goal(&self) -> f64 {
        let dx = self.goal_x - self.x;
        let dy = self.goal_y - self.y;
        (dx * dx + dy * dy).sqrt()
    }

    fn angle_to_goal(&self) -> f64 {
        let dx = self.goal_x - self.x;
        let dy = self.goal_y - self.y;
        dy.atan2(dx)
    }

    fn perceive(&self, terrain: &Terrain) -> Vec<RayResult> {
        let arc_rad = self.perception_arc.to_radians();
        let half_arc = arc_rad / 2.0;
        let step_dist = self.perception_range / self.perception_steps as f64;

        let mut results = Vec::new();
        let n = self.perception_rays.max(1);

        for i in 0..n {
            let t = if n == 1 { 0.5 } else { i as f64 / (n - 1) as f64 };
            let angle = (self.heading - half_arc + t * arc_rad).rem_euclid(2.0 * PI);

            let mut blocked = false;
            let mut total_slope = 0.0;
            let mut min_elev = 1.0_f64;
            let mut max_elev = 0.0_f64;
            let mut max_water_prox = 0.0_f64;

            for step in 1..=self.perception_steps {
                let dist = step as f64 * step_dist;
                let lx_f = self.x + angle.cos() * dist;
                let ly_f = self.y + angle.sin() * dist;

                if lx_f < 0.0 || ly_f < 0.0
                    || lx_f >= terrain.width  as f64
                    || ly_f >= terrain.height as f64
                {
                    blocked = true;
                    break;
                }

                let lx = lx_f as usize;
                let ly = ly_f as usize;

                if terrain.is_water(lx, ly) {
                    blocked = true;
                    break;
                }

                let slope = terrain.slopemap[ly][lx];
                let elev  = terrain.heightmap[ly][lx];
                let wprox = terrain.water_proximity(lx, ly, 3);

                total_slope += slope;
                if elev < min_elev { min_elev = elev; }
                if elev > max_elev { max_elev = elev; }
                if wprox > max_water_prox { max_water_prox = wprox; }
            }

            let avg_slope = total_slope / self.perception_steps as f64;

            results.push(RayResult {
                angle,
                blocked,
                _total_slope: total_slope,
                avg_slope,
                _min_elev: min_elev,
                _max_elev: max_elev,
                water_proximity: max_water_prox,
            });
        }

        results
    }

    fn choose_heading(&self, rays: &[RayResult], turn_rate: f64, exploring: bool) -> f64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();

        let goal_angle = self.angle_to_goal();

        let mut best_score = f64::MAX;
        let mut best_angle = self.heading;

        for ray in rays {
            if ray.blocked { continue; }

            // ── Slope penalty ──
            let slope_penalty = ray.avg_slope * 10.0;

            // ── Goal alignment penalty ──
            // When exploring ignore goal direction
            let goal_penalty = if exploring {
                0.0
            } else {
                let mut diff = goal_angle - ray.angle;
                while diff >  PI { diff -= 2.0 * PI; }
                while diff < -PI { diff += 2.0 * PI; }
                diff.abs() * self.goal_bias * 2.0
            };

            // ── Momentum penalty -- prefer not to turn sharply ──
            let mut heading_diff = ray.angle - self.heading;
            while heading_diff >  PI { heading_diff -= 2.0 * PI; }
            while heading_diff < -PI { heading_diff += 2.0 * PI; }
            let momentum_penalty = heading_diff.abs() * self.momentum;

            // ── Boundary proximity penalty ──
            let boundary_pen = ray.water_proximity * self.boundary_penalty;

            // ── Random noise -- scaled and larger for more variance ──
            let noise = rng.gen_range(0.0..self.noise_scale);

            let score = slope_penalty
                      + goal_penalty
                      + momentum_penalty
                      + boundary_pen
                      + noise;

            if score < best_score {
                best_score = score;
                best_angle = ray.angle;
            }
        }

        // All rays blocked -- turn around with scatter
        if best_score == f64::MAX {
            let scatter = rng.gen_range(-PI * 0.5..PI * 0.5);
            return (self.heading + PI + scatter).rem_euclid(2.0 * PI);
        }

        // Smooth heading toward best angle respecting turn_rate
        let mut diff = best_angle - self.heading;
        while diff >  PI { diff -= 2.0 * PI; }
        while diff < -PI { diff += 2.0 * PI; }

        let max_turn = turn_rate * 2.0;
        let clamped = diff.clamp(-max_turn, max_turn);
        (self.heading + clamped).rem_euclid(2.0 * PI)
    }

    fn tick(&mut self, terrain: &Terrain, turn_rate: f64, base_speed: f64) {
        use rand::Rng;
        let mut rng = rand::thread_rng();

        if self.reached_goal { return; }

        if self.distance_to_goal() < 10.0 {
            self.reached_goal = true;
            return;
        }

        self.trail.push((self.x, self.y));
        if self.trail.len() > self.max_trail {
            self.trail.remove(0);
        }

        self.steps_taken += 1;

        // ── Decide if exploring this step ──
        let exploring = if self.explore_countdown > 0 {
            self.explore_countdown -= 1;
            true
        } else if rng.gen_range(0.0..1.0) < self.exploration_rate {
            // Start a burst of exploration (5-15 steps)
            self.explore_countdown = rng.gen_range(5..15);
            true
        } else {
            false
        };

        // ── Goal proximity override ──
        // If close enough just head straight to goal ignoring terrain scoring
        let dist = self.distance_to_goal();
        if dist < self.perception_range * 1.5 {
            self.heading = self.angle_to_goal();
            self.last_rays = Vec::new();
        } else {
            // ── Normal perception ──
            let rays = self.perceive(terrain);
            self.heading = self.choose_heading(&rays, turn_rate, exploring);
            self.last_rays = rays;
        }

        // ── Move ──
        let cx = (self.x as usize).clamp(0, terrain.width - 1);
        let cy = (self.y as usize).clamp(0, terrain.height - 1);
        let current_elev = terrain.heightmap[cy][cx];

        let new_x = (self.x + self.heading.cos() * base_speed)
            .clamp(0.0, terrain.width  as f64 - 1.0);
        let new_y = (self.y + self.heading.sin() * base_speed)
            .clamp(0.0, terrain.height as f64 - 1.0);

        let nx = new_x as usize;
        let ny = new_y as usize;
        let target_elev = terrain.heightmap[ny][nx];

        // Final water block
        if terrain.is_water(nx, ny) {
            let scatter = rng.gen_range(-PI * 0.5..PI * 0.5);
            self.heading = (self.heading + PI + scatter).rem_euclid(2.0 * PI);
            return;
        }

        // Energy cost
        let delta = target_elev - current_elev;
        let slope_cost = if delta > 0.0 {
            self.base_cost + delta * self.uphill_cost
        } else {
            self.base_cost + delta.abs() * self.uphill_cost * self.downhill_discount
        };

        self.energy -= slope_cost;
        self.x = new_x;
        self.y = new_y;
    }
}

// ── App ───────────────────────────────────────────────────────

struct TopoApp {
    terrain: Terrain,
    show_grid: bool,
    show_slope: bool,
    slope_opacity: f32,
    show_perception: bool,
    agent: Option<Agent>,
    running: bool,
    turn_rate: f64,
    base_speed: f64,
    sim_speed: u32,
    tick_accumulator: f32,
}

impl TopoApp {
    fn new() -> Self {
        let terrain = Terrain::new(400, 400);
        let agent = TopoApp::make_agent(&terrain);
        TopoApp {
            terrain,
            show_grid: false,
            show_slope: false,
            slope_opacity: 0.6,
            show_perception: true,
            agent,
            running: false,
            turn_rate: 0.3,
            base_speed: 2.0,
            sim_speed: 10,
            tick_accumulator: 0.0,
        }
    }

    fn make_agent(terrain: &Terrain) -> Option<Agent> {
        let start = TopoApp::find_land(terrain, 5, 5);
        let goal  = TopoApp::find_land(terrain, terrain.width - 5, terrain.height - 5);
        match (start, goal) {
            (Some((sx, sy)), Some((gx, gy))) =>
                Some(Agent::new(sx as f64, sy as f64, gx as f64, gy as f64)),
            _ => None,
        }
    }

    fn find_land(terrain: &Terrain, cx: usize, cy: usize) -> Option<(usize, usize)> {
        for radius in 0..100usize {
            for dy in -(radius as i32)..=(radius as i32) {
                for dx in -(radius as i32)..=(radius as i32) {
                    let x = cx as i32 + dx;
                    let y = cy as i32 + dy;
                    if x >= 0 && y >= 0
                        && x < terrain.width  as i32
                        && y < terrain.height as i32
                    {
                        let x = x as usize;
                        let y = y as usize;
                        if !terrain.is_water(x, y) {
                            return Some((x, y));
                        }
                    }
                }
            }
        }
        None
    }
}

impl eframe::App for TopoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {

        if self.running {
            if let Some(agent) = &mut self.agent {
                if !agent.reached_goal && agent.energy > 0.0 {
                    self.tick_accumulator += ctx.input(|i| i.unstable_dt);
                    let tps = self.sim_speed as f32;
                    while self.tick_accumulator >= 1.0 / tps {
                        agent.tick(&self.terrain, self.turn_rate, self.base_speed);
                        self.tick_accumulator -= 1.0 / tps;
                    }
                } else {
                    self.running = false;
                }
            }
            ctx.request_repaint();
        }

        // ── Left panel ──
        egui::SidePanel::left("controls").min_width(240.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {

                ui.heading("Topology Sim");
                ui.separator();

                ui.strong("Terrain");
                ui.label("Seed:");
                let mut seed_i32 = self.terrain.seed as i32;
                if ui.add(egui::Slider::new(&mut seed_i32, 0..=999)).changed() {
                    self.terrain.seed = seed_i32 as u32;
                }
                ui.label("Scale:");
                ui.add(egui::Slider::new(&mut self.terrain.scale, 20.0..=500.0));
                ui.label("Octaves:");
                let mut oct = self.terrain.octaves;
                if ui.add(egui::Slider::new(&mut oct, 1..=6)).changed() {
                    self.terrain.octaves = oct;
                }
                ui.label("Water level (0 = no water):");
                ui.add(egui::Slider::new(&mut self.terrain.water_level, 0.0..=0.5));

                ui.separator();
                if ui.button("🎲 Generate").clicked() {
                    self.terrain.generate();
                    self.agent = TopoApp::make_agent(&self.terrain);
                    self.running = false;
                }
                if ui.button("🎲 Random Seed").clicked() {
                    self.terrain.seed = rand_seed();
                    self.terrain.generate();
                    self.agent = TopoApp::make_agent(&self.terrain);
                    self.running = false;
                }

                ui.separator();
                ui.strong("Simulation");
                if self.running {
                    if ui.button("⏸ Pause").clicked() { self.running = false; }
                } else {
                    if ui.button("▶ Run").clicked() { self.running = true; }
                }
                if ui.button("⏭ Step Once").clicked() {
                    if let Some(agent) = &mut self.agent {
                        agent.tick(&self.terrain, self.turn_rate, self.base_speed);
                    }
                }
                if ui.button("⟳ Reset Agent").clicked() {
                    self.agent = TopoApp::make_agent(&self.terrain);
                    self.running = false;
                }
                ui.label("Speed (ticks/sec):");
                ui.add(egui::Slider::new(&mut self.sim_speed, 1..=120));
                ui.label("Turn rate:");
                ui.add(egui::Slider::new(&mut self.turn_rate, 0.05..=1.5));
                ui.label("Base speed:");
                ui.add(egui::Slider::new(&mut self.base_speed, 0.5..=5.0));

                ui.separator();
                ui.strong("Navigation");
                if let Some(agent) = &mut self.agent {
                    ui.label("Goal bias:");
                    ui.add(egui::Slider::new(&mut agent.goal_bias, 0.0..=1.0));
                    ui.label("Uphill cost:");
                    ui.add(egui::Slider::new(&mut agent.uphill_cost, 0.0..=20.0));
                    ui.label("Downhill discount:");
                    ui.add(egui::Slider::new(&mut agent.downhill_discount, 0.0..=1.0));
                    ui.label("Base cost/step:");
                    ui.add(egui::Slider::new(&mut agent.base_cost, 0.1..=2.0));
                    ui.label("Slope threshold:");
                    ui.add(egui::Slider::new(&mut agent.slope_threshold, 0.1..=1.0));
                }

                ui.separator();
                ui.strong("Non-Determinism");
                if let Some(agent) = &mut self.agent {
                    ui.label("Exploration rate (0=none):");
                    ui.add(egui::Slider::new(&mut agent.exploration_rate, 0.0..=0.3));
                    ui.label("Noise scale:");
                    ui.add(egui::Slider::new(&mut agent.noise_scale, 0.0..=5.0));
                    ui.label("Momentum (resist turns):");
                    ui.add(egui::Slider::new(&mut agent.momentum, 0.0..=2.0));
                    ui.label("Boundary penalty:");
                    ui.add(egui::Slider::new(&mut agent.boundary_penalty, 0.0..=10.0));
                }

                ui.separator();
                ui.strong("Perception");
                if let Some(agent) = &mut self.agent {
                    ui.label("Range:");
                    ui.add(egui::Slider::new(&mut agent.perception_range, 5.0..=100.0));
                    ui.label("Arc (degrees):");
                    ui.add(egui::Slider::new(&mut agent.perception_arc, 30.0..=360.0));
                    ui.label("Rays:");
                    let mut rays = agent.perception_rays;
                    if ui.add(egui::Slider::new(&mut rays, 1..=36)).changed() {
                        agent.perception_rays = rays;
                    }
                    ui.label("Steps per ray:");
                    let mut steps = agent.perception_steps;
                    if ui.add(egui::Slider::new(&mut steps, 1..=20)).changed() {
                        agent.perception_steps = steps;
                    }
                }

                ui.separator();
                ui.strong("Agent Status");
                if let Some(agent) = &self.agent {
                    let cx = (agent.x as usize).clamp(0, self.terrain.width - 1);
                    let cy = (agent.y as usize).clamp(0, self.terrain.height - 1);
                    let elev = self.terrain.heightmap[cy][cx];
                    ui.label(format!("  Pos:      ({:.0}, {:.0})", agent.x, agent.y));
                    ui.label(format!("  Goal:     ({:.0}, {:.0})", agent.goal_x, agent.goal_y));
                    ui.label(format!("  Dist:     {:.0}", agent.distance_to_goal()));
                    ui.label(format!("  Elev:     {:.3}", elev));
                    ui.label(format!("  Zone:     {}", self.terrain.zone_name(elev)));
                    ui.label(format!("  Energy:   {:.1}", agent.energy));
                    ui.label(format!("  Steps:    {}", agent.steps_taken));
                    ui.label(format!("  Exploring:{}", agent.explore_countdown > 0));

                    if agent.reached_goal {
                        ui.colored_label(Color32::from_rgb(100, 255, 100), "✓ GOAL REACHED");
                    } else if agent.energy <= 0.0 {
                        ui.colored_label(Color32::from_rgb(255, 100, 100), "✗ OUT OF ENERGY");
                    }
                }

                ui.separator();
                ui.strong("Display");
                ui.checkbox(&mut self.show_grid, "Show grid");
                ui.checkbox(&mut self.show_slope, "Show slope overlay");
                if self.show_slope {
                    ui.label("Slope opacity:");
                    ui.add(egui::Slider::new(&mut self.slope_opacity, 0.1..=1.0));
                }
                ui.checkbox(&mut self.show_perception, "Show perception rays");

                ui.separator();
                ui.strong("Elevation Key");
                ui.colored_label(Color32::from_rgb(20,  60,  180), "■ Water");
                ui.colored_label(Color32::from_rgb(194, 178, 128), "■ Beach");
                ui.colored_label(Color32::from_rgb(80,  160, 60),  "■ Lowland");
                ui.colored_label(Color32::from_rgb(100, 120, 40),  "■ Highland");
                ui.colored_label(Color32::from_rgb(150, 130, 110), "■ Mountain");
                ui.colored_label(Color32::from_rgb(220, 220, 230), "■ Snow");

            }); // end ScrollArea
        }); // end SidePanel

        // ── Central panel ──
        egui::CentralPanel::default().show(ctx, |ui| {
            let available = ui.available_size();
            let (response, painter) = ui.allocate_painter(available, egui::Sense::hover());
            let rect = response.rect;

            let cell_w = rect.width()  / self.terrain.width  as f32;
            let cell_h = rect.height() / self.terrain.height as f32;

            // Terrain
            for y in 0..self.terrain.height {
                for x in 0..self.terrain.width {
                    let elev  = self.terrain.heightmap[y][x];
                    let color = self.terrain.elevation_color(elev);
                    let px = rect.left() + x as f32 * cell_w;
                    let py = rect.top()  + y as f32 * cell_h;
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(px, py),
                            egui::vec2(cell_w + 0.5, cell_h + 0.5),
                        ),
                        0.0,
                        color,
                    );
                }
            }

            // Grid
            if self.show_grid {
                let gc = Color32::from_rgba_unmultiplied(0, 0, 0, 40);
                for i in (0..self.terrain.width).step_by(10) {
                    let x = rect.left() + i as f32 * cell_w;
                    painter.line_segment(
                        [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                        egui::Stroke::new(0.5, gc),
                    );
                }
                for i in (0..self.terrain.height).step_by(10) {
                    let y = rect.top() + i as f32 * cell_h;
                    painter.line_segment(
                        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                        egui::Stroke::new(0.5, gc),
                    );
                }
            }

            // Slope overlay
            if self.show_slope {
                for y in 0..self.terrain.height {
                    for x in 0..self.terrain.width {
                        let slope = self.terrain.slopemap[y][x] as f32;
                        let px = rect.left() + x as f32 * cell_w;
                        let py = rect.top()  + y as f32 * cell_h;

                        let (r, g, b, base_alpha) = if slope < 0.2 {
                            (0, 0, 0, 0u8)
                        } else if slope < 0.5 {
                            let t = (slope - 0.2) / 0.3;
                            (0, (200.0 * t) as u8, 255, (120.0 * t) as u8)
                        } else if slope < 0.75 {
                            let t = (slope - 0.5) / 0.25;
                            (255, (200.0 * (1.0 - t)) as u8, 0, 140)
                        } else {
                            let t = (slope - 0.75) / 0.25;
                            (255, 0, 0, (160.0 + t * 80.0) as u8)
                        };

                        if base_alpha > 0 {
                            let alpha = (base_alpha as f32 * self.slope_opacity) as u8;
                            painter.rect_filled(
                                egui::Rect::from_min_size(
                                    egui::pos2(px, py),
                                    egui::vec2(cell_w + 0.5, cell_h + 0.5),
                                ),
                                0.0,
                                Color32::from_rgba_unmultiplied(r, g, b, alpha),
                            );
                        }
                    }
                }
            }

            // Goal marker
            if let Some(agent) = &self.agent {
                let gx = rect.left() + agent.goal_x as f32 * cell_w;
                let gy = rect.top()  + agent.goal_y as f32 * cell_h;
                painter.circle_filled(egui::pos2(gx, gy), 8.0, Color32::from_rgb(255, 50, 50));
                painter.circle_stroke(egui::pos2(gx, gy), 8.0, egui::Stroke::new(2.0, Color32::WHITE));
                painter.text(
                    egui::pos2(gx + 10.0, gy),
                    egui::Align2::LEFT_CENTER,
                    "GOAL",
                    egui::FontId::proportional(11.0),
                    Color32::WHITE,
                );
            }

            // Trail
            if let Some(agent) = &self.agent {
                let trail_len = agent.trail.len();
                for (i, &(tx, ty)) in agent.trail.iter().enumerate() {
                    let px = rect.left() + tx as f32 * cell_w;
                    let py = rect.top()  + ty as f32 * cell_h;
                    let alpha = (i as f32 / trail_len as f32 * 220.0) as u8;
                    painter.circle_filled(
                        egui::pos2(px, py), 1.5,
                        Color32::from_rgba_unmultiplied(255, 255, 100, alpha),
                    );
                }
            }

            // Perception rays
            if self.show_perception {
                if let Some(agent) = &self.agent {
                    let ax = rect.left() + agent.x as f32 * cell_w;
                    let ay = rect.top()  + agent.y as f32 * cell_h;

                    for ray in &agent.last_rays {
                        let end_x = ax + (ray.angle.cos() as f32) * agent.perception_range as f32 * cell_w;
                        let end_y = ay + (ray.angle.sin() as f32) * agent.perception_range as f32 * cell_h;

                        let color = if ray.blocked {
                            Color32::from_rgba_unmultiplied(255, 50, 50, 120)
                        } else if ray.water_proximity > 0.3 {
                            // Near water boundary -- orange warning
                            Color32::from_rgba_unmultiplied(255, 140, 0, 120)
                        } else {
                            let s = ray.avg_slope as f32;
                            if s < 0.3 {
                                Color32::from_rgba_unmultiplied(50, 255, 50, 100)
                            } else if s < 0.6 {
                                Color32::from_rgba_unmultiplied(255, 200, 0, 100)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 100, 0, 100)
                            }
                        };

                        painter.line_segment(
                            [egui::pos2(ax, ay), egui::pos2(end_x, end_y)],
                            egui::Stroke::new(1.0, color),
                        );
                        painter.circle_filled(egui::pos2(end_x, end_y), 2.0, color);
                    }
                }
            }

            // Agent
            if let Some(agent) = &self.agent {
                let ax = rect.left() + agent.x as f32 * cell_w;
                let ay = rect.top()  + agent.y as f32 * cell_h;

                let line_len = 10.0;
                let hx = ax + (agent.heading.cos() as f32) * line_len;
                let hy = ay + (agent.heading.sin() as f32) * line_len;
                painter.line_segment(
                    [egui::pos2(ax, ay), egui::pos2(hx, hy)],
                    egui::Stroke::new(2.0, Color32::WHITE),
                );

                // Flash cyan when exploring
                let agent_color = if agent.explore_countdown > 0 {
                    Color32::from_rgb(50, 220, 255)
                } else if agent.reached_goal {
                    Color32::from_rgb(100, 255, 100)
                } else if agent.energy <= 0.0 {
                    Color32::from_rgb(255, 50, 50)
                } else {
                    let e = (agent.energy / 500.0).clamp(0.0, 1.0) as f32;
                    Color32::from_rgb(255, (200.0 * e) as u8, (200.0 * e) as u8)
                };

                painter.circle_filled(egui::pos2(ax, ay), 5.0, agent_color);
                painter.circle_stroke(egui::pos2(ax, ay), 5.0, egui::Stroke::new(1.5, Color32::WHITE));

                // Start marker
                if let Some(&(sx, sy)) = agent.trail.first().or(Some(&(agent.x, agent.y))) {
                    let spx = rect.left() + sx as f32 * cell_w;
                    let spy = rect.top()  + sy as f32 * cell_h;
                    painter.circle_filled(egui::pos2(spx, spy), 6.0, Color32::from_rgb(50, 200, 255));
                    painter.text(
                        egui::pos2(spx + 8.0, spy),
                        egui::Align2::LEFT_CENTER,
                        "START",
                        egui::FontId::proportional(11.0),
                        Color32::WHITE,
                    );
                }
            }

            // Hover tooltip
            if let Some(hover_pos) = response.hover_pos() {
                let tx = ((hover_pos.x - rect.left()) / cell_w) as usize;
                let ty = ((hover_pos.y - rect.top())  / cell_h) as usize;
                if tx < self.terrain.width && ty < self.terrain.height {
                    let elev  = self.terrain.heightmap[ty][tx];
                    let slope = self.terrain.slopemap[ty][tx];
                    egui::show_tooltip_at_pointer(
                        ctx, ui.layer_id(), egui::Id::new("topo_tt"), |ui| {
                            ui.label(format!(
                                "({}, {})  elev: {:.3}  slope: {:.3}  zone: {}",
                                tx, ty, elev, slope, self.terrain.zone_name(elev)
                            ));
                        },
                    );
                }
            }

            // Stats overlay
            painter.text(
                egui::pos2(rect.left() + 8.0, rect.top() + 8.0),
                egui::Align2::LEFT_TOP,
                format!(
                    "Seed: {}  Scale: {:.0}  Octaves: {}  Water: {:.2}  Size: {}x{}",
                    self.terrain.seed, self.terrain.scale,
                    self.terrain.octaves, self.terrain.water_level,
                    self.terrain.width, self.terrain.height
                ),
                egui::FontId::proportional(12.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 200),
            );
        });
    }
}

fn rand_seed() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .subsec_nanos()
}