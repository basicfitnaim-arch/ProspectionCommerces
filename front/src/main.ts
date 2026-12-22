import { mount } from "svelte";
import "./styles/polices.css";
import "./styles/tokens.css";
import "leaflet/dist/leaflet.css";
import "leaflet.markercluster/dist/MarkerCluster.css";
import "./styles/commun.css";
import "./styles/app.css";
import "./lib/preferences.svelte";
import App from "./App.svelte";

mount(App, { target: document.getElementById("app")! });
