let chart = null;
let seriesCount = 0;
let meta = { repos: [], groups: [], sources: [] };

const colors = [
    { border: 'rgb(54, 162, 235)', bg: 'rgba(54, 162, 235, 0.2)' },
    { border: 'rgb(255, 99, 132)', bg: 'rgba(255, 99, 132, 0.2)' },
    { border: 'rgb(75, 192, 192)', bg: 'rgba(75, 192, 192, 0.2)' },
    { border: 'rgb(255, 205, 86)', bg: 'rgba(255, 205, 86, 0.2)' },
    { border: 'rgb(153, 102, 255)', bg: 'rgba(153, 102, 255, 0.2)' },
    { border: 'rgb(255, 159, 64)', bg: 'rgba(255, 159, 64, 0.2)' },
];

async function init() {
    const [repos, groups, sources] = await Promise.all([
        fetch('/api/repos').then(r => r.json()),
        fetch('/api/groups').then(r => r.json()),
        fetch('/api/sources').then(r => r.json()),
    ]);

    meta = { repos, groups, sources };
    
    // Initial series
    populateFilters(0);
    seriesCount = 1;

    // Default date range (last 30 days)
    const end = new Date();
    const start = new Date();
    start.setDate(end.getDate() - 30);
    document.getElementById('start-date').value = start.toISOString().split('T')[0];
    document.getElementById('end-date').value = end.toISOString().split('T')[0];

    updateChart();
}

function populateFilters(id) {
    const reposDiv = document.getElementById(`repos-${id}`);
    const groupsDiv = document.getElementById(`groups-${id}`);
    const sourcesDiv = document.getElementById(`sources-${id}`);

    meta.sources.forEach(s => {
        sourcesDiv.innerHTML += `<div><label class="flex items-center"><input type="checkbox" value="${s.id}" class="mr-2"> ${s.source}</label></div>`;
    });

    meta.groups.forEach(g => {
        groupsDiv.innerHTML += `<div><label class="flex items-center"><input type="checkbox" value="${g.id}" class="mr-2"> ${g.name}</label></div>`;
    });

    meta.repos.forEach(r => {
        reposDiv.innerHTML += `<div><label class="flex items-center"><input type="checkbox" value="${r.id}" class="mr-2" title="${r.owner}"> ${r.repo}</label></div>`;
    });
}

function addSeries() {
    if (seriesCount >= colors.length) return;
    
    const id = seriesCount;
    const container = document.getElementById('series-container');
    const newSeries = document.createElement('div');
    newSeries.className = 'series-config border p-3 rounded bg-gray-50';
    newSeries.id = `series-${id}`;
    newSeries.innerHTML = `
        <div class="flex justify-between items-center mb-2">
            <h3 class="font-medium">Series ${id + 1}</h3>
            <div class="flex space-x-1">
                <input type="text" placeholder="Label" class="series-label border rounded px-2 py-1 text-sm w-32" value="Series ${id + 1}">
                <button onclick="removeSeries(${id})" class="text-red-500 hover:text-red-700 font-bold px-1">×</button>
            </div>
        </div>
        <div class="mb-2">
            <label class="block text-xs font-bold uppercase text-gray-500 mb-1">Sources</label>
            <div id="sources-${id}" class="filter-section space-y-1 text-sm border bg-white p-2 rounded"></div>
        </div>
        <div class="mb-2">
            <label class="block text-xs font-bold uppercase text-gray-500 mb-1">Groups</label>
            <div id="groups-${id}" class="filter-section space-y-1 text-sm border bg-white p-2 rounded"></div>
        </div>
        <div class="mb-2">
            <label class="block text-xs font-bold uppercase text-gray-500 mb-1">Repositories</label>
            <div id="repos-${id}" class="filter-section space-y-1 text-sm border bg-white p-2 rounded"></div>
        </div>
    `;
    container.appendChild(newSeries);
    populateFilters(id);
    seriesCount++;
}

function removeSeries(id) {
    const el = document.getElementById(`series-${id}`);
    el.remove();
}

function setDateRange(type) {
    const end = new Date();
    const start = new Date();
    if (type === 'week') {
        start.setDate(end.getDate() - 7);
    } else if (type === 'year') {
        start.setFullYear(end.getFullYear() - 1);
    } else if (type === 'ytd') {
        start.setMonth(0, 1);
    }
    document.getElementById('start-date').value = start.toISOString().split('T')[0];
    document.getElementById('end-date').value = end.toISOString().split('T')[0];
    updateChart();
}

async function updateChart() {
    const startDate = document.getElementById('start-date').value;
    const endDate = document.getElementById('end-date').value;
    
    const queries = [];
    const seriesConfigs = document.querySelectorAll('.series-config');
    
    seriesConfigs.forEach(el => {
        const id = el.id.split('-')[1];
        const label = el.querySelector('.series-label').value;
        const sources = Array.from(el.querySelectorAll(`#sources-${id} input:checked`)).map(i => parseInt(i.value));
        const groups = Array.from(el.querySelectorAll(`#groups-${id} input:checked`)).map(i => parseInt(i.value));
        const repos = Array.from(el.querySelectorAll(`#repos-${id} input:checked`)).map(i => parseInt(i.value));
        
        queries.push({ label, sources, groups, repos });
    });

    const response = await fetch('/api/stats', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
            queries,
            start_date: startDate || null,
            end_date: endDate || null
        })
    });

    const data = await response.json();
    renderChart(data);
    renderTable(data);
}

function renderChart(seriesList) {
    const ctx = document.getElementById('mainChart').getContext('2d');
    
    // Aggregate all unique dates for labels
    const allDates = new Set();
    seriesList.forEach(s => s.points.forEach(p => allDates.add(p.date)));
    const sortedDates = Array.from(allDates).sort();

    const datasets = seriesList.map((s, i) => {
        const color = colors[i % colors.length];
        
        // Map points to sorted dates, filling gaps with 0 or null
        const dataMap = {};
        s.points.forEach(p => dataMap[p.date] = p.count);
        const data = sortedDates.map(d => dataMap[d] || 0);

        return {
            label: s.label,
            data: data,
            borderColor: color.border,
            backgroundColor: color.bg,
            fill: true,
            tension: 0.2
        };
    });

    if (chart) {
        chart.destroy();
    }

    chart = new Chart(ctx, {
        type: 'line',
        data: {
            labels: sortedDates,
            datasets: datasets
        },
        options: {
            responsive: true,
            maintainAspectRatio: false,
            scales: {
                y: {
                    beginAtZero: true,
                    title: { display: true, text: 'Downloads' }
                },
                x: {
                    title: { display: true, text: 'Date' }
                }
            },
            interaction: {
                intersect: false,
                mode: 'index',
            },
            plugins: {
                tooltip: {
                    position: 'nearest'
                }
            }
        }
    });
}

function renderTable(seriesList) {
    const table = document.getElementById('data-table');
    const thead = table.querySelector('thead tr');
    const tbody = table.querySelector('tbody');

    // Reset table
    thead.innerHTML = '<th class="p-2 border">Date</th>';
    tbody.innerHTML = '';

    if (seriesList.length === 0) return;

    // Add series headers
    seriesList.forEach(s => {
        thead.innerHTML += `<th class="p-2 border">${s.label}</th>`;
    });

    // Aggregate all unique dates
    const allDates = new Set();
    seriesList.forEach(s => s.points.forEach(p => allDates.add(p.date)));
    const sortedDates = Array.from(allDates).sort().reverse(); // Newest first

    sortedDates.forEach(date => {
        let rowHtml = `<tr class="border-b hover:bg-gray-50"><td class="p-2 border">${date}</td>`;
        seriesList.forEach(s => {
            const point = s.points.find(p => p.date === date);
            const count = point ? point.count.toLocaleString() : '0';
            rowHtml += `<td class="p-2 border">${count}</td>`;
        });
        rowHtml += '</tr>';
        tbody.innerHTML += rowHtml;
    });
}

init();
