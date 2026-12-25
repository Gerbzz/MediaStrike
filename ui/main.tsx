import React from 'react';
import { createRoot } from 'react-dom/client';
import './styles/tokens.css';
import './styles/studio.css';
import { App } from './App';

const container = document.getElementById('root');
if (!container) {
  throw new Error('MediaStrike root mount node not found');
}

createRoot(container).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
