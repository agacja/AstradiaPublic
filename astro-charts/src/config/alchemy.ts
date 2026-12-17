import { createConfig } from '@account-kit/react';
import { sepolia, mainnet, base, baseSepolia, arbitrum, arbitrumSepolia, hyperliquid, alchemy } from '@account-kit/infra';


const apiKey = import.meta.env.VITE_ALCHEMY_API_KEY || 'demo-api-key';
const policyId = import.meta.env.VITE_ALCHEMY_POLICY_ID;

const networkMap = {
  sepolia,
  mainnet,
  base,
  'base-sepolia': baseSepolia,
  arbitrum,
  'arbitrum-sepolia': arbitrumSepolia,
  hyperliquid,
} as const;

const networkName = (import.meta.env.VITE_ALCHEMY_NETWORK || 'hyperliquid') as keyof typeof networkMap;
const chain = networkMap[networkName] || hyperliquid;

// UI Configuration for Auth Modals
const uiConfig = {
  // Theme and branding
  theme: 'dark' as const,
  illustrationStyle: 'outline' as const,

  // Authentication configuration
  auth: {
    // Custom header with Astradia branding
    header: 'Welcome to Astradia',
    sections: [
      // Email with OTP verification
      [{ type: 'email' as const }],
      // Social login options - Alchemy supports: google, apple, facebook, twitch, auth0
      [
        { type: 'social' as const, authProviderId: 'google' as const, mode: 'popup' as const },
        { type: 'social' as const, authProviderId: 'apple' as const, mode: 'popup' as const },
      ],
    ],
    // Add email OTP capability
    addPasskeyOnSignup: false,
  },
};

export const alchemyConfig = createConfig(
  {
    // Transport with Alchemy API key
    transport: alchemy({ apiKey }),

    // Chain configuration
    chain,

    // Gas policy for sponsored transactions (optional)
    policyId,

    // SSR mode disabled for client-side React
    ssr: false,

    // Enable popup-based OAuth (Google, Twitter)
    enablePopupOauth: true,
  },
  uiConfig
);

// Debug: Log config to verify ui is set
console.log('Alchemy config created:', { hasUi: !!alchemyConfig.ui, ui: alchemyConfig.ui });
