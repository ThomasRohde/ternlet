// An isolated page with a scrollable parts list and repeatable WebMCP work.
// Each tab is served from a different loopback origin with the same tool names.
function installStation(station) {
    const signal = event => { new Image().src = "/" + event; };
    let clicks = 0, revision = 0;
    const button = document.querySelector("#check");
    button.onclick = () => {
        button.textContent = "Checks " + ++clicks;
        signal("clicked");
    };
    addEventListener("scrollend", () => signal("scrolled"));
    for (let i = 0; i < 160; i++) {
        const row = document.querySelector("tbody").insertRow();
        for (const cell of ["Frame " + (i + 1), ["Wheel", "Fork", "Stem", "Saddle"][i % 4],
                            200 + i * 3 + " mm", i % 2 ? "Graphite" : "Copper"]) {
            row.insertCell().textContent = cell;
        }
    }

    const record = properties => ({
        type: "object", properties, additionalProperties: false, required: Object.keys(properties)
    });
    const text = {type: "string"};
    const number = {type: "integer"};
    const vector = {type: "array", items: number, minItems: 3, maxItems: 3};
    const part = record({
        label: text, section: text, position: vector, rotation: vector, dimensions: vector,
        surface: record({finish: text, swatch: text, roughness: number}),
        quality: record({triangles: number, toleranceMicrons: number})
    });
    const inputSchema = record({
        station: number, serial: number, parts: {type: "array", items: part}
    });
    const register = (name, read) => {
        document.modelContext.registerTool({
            name,
            description: read ? "Inspect the proposed frame parts." : "Apply one frame revision.",
            annotations: {readOnlyHint: read, destructiveHint: false, openWorldHint: false},
            inputSchema,
            execute: async args => {
                if (args.station !== station || !args.parts.length) throw Error("Wrong station");
                if (!read) {
                    if (args.serial !== revision + 1) throw Error("Wrong revision");
                    document.querySelector("#revision").textContent = "Revision " + ++revision;
                }
                const triangles = args.parts.reduce((n, item) => n + item.quality.triangles, 0);
                return {station, serial: args.serial, revision, triangles, parts: args.parts};
            }
        });
    };
    register("frame_inspect", true);
    register("frame_apply", false);
    for (let i = 1; i <= 13; i++) register("part_inspect_" + i, true);
    signal("ready");
}
